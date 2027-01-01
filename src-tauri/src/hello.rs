//! Opening the vault with Windows Hello: a face, a fingerprint or the Windows PIN.
//!
//! Windows never hands out a face or a fingerprint, and a plain "yes, it was them" would be worth little, because
//! other software could fake it. So nothing here is a yes or no. Setting this up makes a private key inside the
//! security chip (TPM), which Windows uses only after Hello says yes. What it signs becomes the key that
//! unwraps the vault key. Without that signature, the file below is only noise.
//!
//! The Master Password keeps working always, and is asked for again after some time so that it isn't forgotten.

use std::fs;
use std::path::Path;

use hmac::{Hmac, Mac};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zeroize::{Zeroize, Zeroizing};

use crate::crypto::{self, VaultKey};
use crate::error::{AppError, AppResult};
use crate::paths::hello_path;
use crate::{dpapi, header};

/// After this many days the Master Password is needed once.
pub const MASTER_PASSWORD_DAYS: i64 = 14;
const VERSION: u32 = 1;
const KEY_LABEL: &[u8] = b"ahiram-hello-key-v1";

/// What is kept on disk, and that only encrypted for this Windows user (DPAPI).
#[derive(Serialize, Deserialize)]
struct HelloFile {
    version: u32,
    challenge_hex: String,
    salt_hex: String,
    nonce_hex: String,
    wrapped_dek_hex: String,
}

/// What has to be signed, and how often the vault had been locked when that was asked.
pub struct Ticket {
    pub key_name: String,
    pub challenge: Vec<u8>,
    pub(crate) locks: u64,
}

/// The name of this vault's key in Windows. It depends on the folder, so a test vault can't replace the real one's key.
pub fn key_name(data_dir: &Path) -> String {
    let hash = Sha256::digest(data_dir.to_string_lossy().to_lowercase().as_bytes());
    format!("Ahiram-{}", hex::encode(&hash[..8]))
}

pub fn new_challenge() -> Vec<u8> {
    crypto::random_bytes(32)
}

pub fn is_on(data_dir: &Path) -> bool {
    hello_path(data_dir).exists()
}

pub fn password_due(last_master_password_at: i64, now: i64) -> bool {
    // A clock that was turned back counts as due too.
    now < last_master_password_at || now - last_master_password_at >= MASTER_PASSWORD_DAYS * 86_400
}

/// The one-step key derivation of NIST SP 800-56C, with HMAC-SHA256.
fn key_from_signature(signature: &[u8], salt: &[u8]) -> AppResult<VaultKey> {
    if signature.len() < 32 {
        return Err(AppError::msg("Windows Hello gave no usable answer"));
    }
    let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(salt).map_err(|_| AppError::msg("Invalid key length"))?;
    mac.update(&1u32.to_be_bytes());
    mac.update(signature);
    mac.update(KEY_LABEL);
    let mut out = mac.finalize().into_bytes();
    let key = VaultKey::from_slice(&out);
    out.as_mut_slice().zeroize();
    key
}

/// Ties the wrapped key to its vault and its challenge.
fn bound_to(vault_id: &str, challenge: &[u8]) -> Vec<u8> {
    [b"ahiram-hello-wrap-v1".as_slice(), challenge, vault_id.as_bytes()].concat()
}

pub fn save(data_dir: &Path, vault_id: &str, challenge: &[u8], signature: &[u8], dek: &VaultKey) -> AppResult<()> {
    let salt = crypto::random_bytes(32);
    let key = key_from_signature(signature, &salt)?;
    let (nonce, wrapped) = crypto::encrypt(&key, &dek.0, &bound_to(vault_id, challenge))?;
    let file = HelloFile {
        version: VERSION,
        challenge_hex: hex::encode(challenge),
        salt_hex: hex::encode(salt),
        nonce_hex: hex::encode(nonce),
        wrapped_dek_hex: hex::encode(wrapped),
    };
    header::write_file_durable(&hello_path(data_dir), &dpapi::protect(&serde_json::to_vec(&file)?)?)
}

fn damaged() -> AppError {
    AppError::msg("The Windows Hello file can't be read. Use your Master Password, then turn Windows Hello off and on again in Settings.")
}

fn load(data_dir: &Path) -> AppResult<HelloFile> {
    let blob = fs::read(hello_path(data_dir)).map_err(|_| AppError::msg("Windows Hello is not turned on for this vault"))?;
    let plain = dpapi::unprotect(&blob).map_err(|_| damaged())?;
    let file: HelloFile = serde_json::from_slice(&plain).map_err(|_| damaged())?;
    if file.version != VERSION {
        return Err(damaged());
    }
    Ok(file)
}

pub fn challenge(data_dir: &Path) -> AppResult<Vec<u8>> {
    hex::decode(load(data_dir)?.challenge_hex).map_err(|_| damaged())
}

pub fn open(data_dir: &Path, vault_id: &str, signature: &[u8]) -> AppResult<VaultKey> {
    let file = load(data_dir)?;
    let part = |text: &str| hex::decode(text).map_err(|_| damaged());
    let key = key_from_signature(signature, &part(&file.salt_hex)?)?;
    let bound = bound_to(vault_id, &part(&file.challenge_hex)?);
    let plain = crypto::decrypt(&key, &part(&file.nonce_hex)?, &part(&file.wrapped_dek_hex)?, &bound)
        .map(Zeroizing::new)
        .map_err(|_| AppError::msg("Windows Hello couldn't open this vault. Use your Master Password, then turn Windows Hello off and on again in Settings."))?;
    VaultKey::from_slice(&plain)
}

/// Turns it off: the file goes first, then the key in Windows, so that an old copy of the file is useless too.
pub fn forget(data_dir: &Path) -> AppResult<()> {
    let path = hello_path(data_dir);
    if !path.exists() {
        return Ok(());
    }
    fs::remove_file(path)?;
    if !pretend() {
        let name = key_name(data_dir);
        std::thread::spawn(move || system::delete_key(&name));
    }
    Ok(())
}

/// Whether this PC can do it safely. The error says what is missing.
pub fn check_pc() -> AppResult<()> {
    if pretend() {
        return Ok(());
    }
    system::check_pc()
}

/// Makes this vault's key, replacing an older one. Windows asks the person.
pub fn create_key(name: &str) -> AppResult<()> {
    if pretend() {
        return Ok(());
    }
    let _only = OnePrompt::start()?;
    system::create_key(name)
}

/// Windows asks the person, and then signs. Never call this while holding the vault: it can take minutes.
pub fn sign(name: &str, challenge: &[u8]) -> AppResult<Zeroizing<Vec<u8>>> {
    if pretend() {
        return Ok(Zeroizing::new(Sha256::digest([name.as_bytes(), challenge].concat()).to_vec()));
    }
    let _only = OnePrompt::start()?;
    system::sign(name, challenge)
}

/// For the automatic tests, which have no face to show. Not in the real app: only debug builds look at this.
fn pretend() -> bool {
    cfg!(debug_assertions) && std::env::var("AHIRAM_PRETEND_HELLO").is_ok_and(|v| v == "1")
}

static ASKING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

struct OnePrompt;

impl OnePrompt {
    fn start() -> AppResult<Self> {
        if ASKING.swap(true, std::sync::atomic::Ordering::SeqCst) {
            return Err(AppError::msg("Windows Hello is already asking"));
        }
        Ok(Self)
    }
}

impl Drop for OnePrompt {
    fn drop(&mut self) {
        ASKING.store(false, std::sync::atomic::Ordering::SeqCst);
    }
}

#[cfg(not(windows))]
mod system {
    use super::*;

    fn no() -> AppError {
        AppError::msg("Windows Hello needs Windows")
    }
    pub fn check_pc() -> AppResult<()> {
        Err(no())
    }
    pub fn create_key(_name: &str) -> AppResult<()> {
        Err(no())
    }
    pub fn sign(_name: &str, _challenge: &[u8]) -> AppResult<Zeroizing<Vec<u8>>> {
        Err(no())
    }
    pub fn delete_key(_name: &str) {}
}

#[cfg(windows)]
mod system {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::time::Duration;
    use windows::core::{w, HSTRING};
    use windows::Security::Credentials::{KeyCredentialCreationOption, KeyCredentialManager, KeyCredentialStatus};
    use windows::Storage::Streams::{DataReader, DataWriter};
    use windows::Win32::System::TpmBaseServices::{Tbsi_GetDeviceInfo, TPM_DEVICE_INFO, TPM_VERSION_20};
    use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, SetForegroundWindow};

    fn failed(err: windows::core::Error) -> AppError {
        AppError::msg(format!("Windows Hello didn't work: {}", err.message()))
    }

    fn check(status: KeyCredentialStatus) -> AppResult<()> {
        Err(AppError::msg(match status {
            KeyCredentialStatus::Success => return Ok(()),
            KeyCredentialStatus::UserCanceled | KeyCredentialStatus::UserPrefersPassword => "Windows Hello was cancelled",
            KeyCredentialStatus::NotFound => {
                "Windows no longer has the key for this vault, for example after a PIN reset. Use your Master Password, then turn Windows Hello off and on again in Settings."
            }
            KeyCredentialStatus::SecurityDeviceLocked => {
                "The security chip is locked after too many wrong tries. Use your Master Password."
            }
            _ => "Windows Hello didn't work. Use your Master Password.",
        }))
    }

    /// Without the chip, Windows keeps the key in a file, where a stolen disk allows guessing the PIN without limit.
    fn has_security_chip() -> bool {
        let mut info = TPM_DEVICE_INFO { structVersion: 1, ..Default::default() };
        let size = std::mem::size_of::<TPM_DEVICE_INFO>() as u32;
        unsafe { Tbsi_GetDeviceInfo(size, &mut info as *mut _ as *mut _) == 0 && info.tpmVersion == TPM_VERSION_20 }
    }

    pub fn check_pc() -> AppResult<()> {
        if !has_security_chip() {
            return Err(AppError::msg("This PC has no active security chip (TPM 2.0), so Windows Hello would not be safe enough for a vault."));
        }
        let ready = KeyCredentialManager::IsSupportedAsync().and_then(|asked| asked.get()).map_err(failed)?;
        if !ready {
            return Err(AppError::msg("Windows Hello is not set up on this PC. Add a face, fingerprint or PIN in Windows first: Settings, Accounts, Sign-in options."));
        }
        Ok(())
    }

    /// Windows sometimes opens its Hello box behind other windows. Chromium brings it to the front the same way.
    struct InFront(Arc<AtomicBool>);

    impl InFront {
        fn start() -> Self {
            let done = Arc::new(AtomicBool::new(false));
            let seen = done.clone();
            std::thread::spawn(move || {
                for _ in 0..40 {
                    std::thread::sleep(Duration::from_millis(100));
                    if seen.load(Ordering::SeqCst) {
                        return;
                    }
                    if let Ok(window) = unsafe { FindWindowW(w!("Credential Dialog Xaml Host"), None) } {
                        let _ = unsafe { SetForegroundWindow(window) };
                        return;
                    }
                }
            });
            Self(done)
        }
    }

    impl Drop for InFront {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    pub fn create_key(name: &str) -> AppResult<()> {
        let _front = InFront::start();
        let made = KeyCredentialManager::RequestCreateAsync(&HSTRING::from(name), KeyCredentialCreationOption::ReplaceExisting)
            .and_then(|asked| asked.get())
            .map_err(failed)?;
        check(made.Status().map_err(failed)?)
    }

    pub fn sign(name: &str, challenge: &[u8]) -> AppResult<Zeroizing<Vec<u8>>> {
        let found = KeyCredentialManager::OpenAsync(&HSTRING::from(name)).and_then(|asked| asked.get()).map_err(failed)?;
        check(found.Status().map_err(failed)?)?;
        let _front = InFront::start();
        let signed = (|| {
            let writer = DataWriter::new()?;
            writer.WriteBytes(challenge)?;
            found.Credential()?.RequestSignAsync(&writer.DetachBuffer()?)?.get()
        })()
        .map_err(failed)?;
        check(signed.Status().map_err(failed)?)?;
        (|| {
            let buffer = signed.Result()?;
            let mut bytes = Zeroizing::new(vec![0u8; buffer.Length()? as usize]);
            DataReader::FromBuffer(&buffer)?.ReadBytes(&mut bytes)?;
            Ok(bytes)
        })()
        .map_err(failed)
    }

    pub fn delete_key(name: &str) {
        let _ = KeyCredentialManager::DeleteAsync(&HSTRING::from(name)).and_then(|asked| asked.get());
    }
}

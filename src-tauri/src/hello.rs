//! Opening the vault without the Master Password: with Windows Hello (a face, a fingerprint or the Windows PIN), or with a
//! USB stick. They are separate. Each has its own file, its own key in the security chip, and can be on without the other.
//!
//! Windows never hands out a face or a fingerprint, and a plain "yes, it was them" would be worth little, because
//! other software could fake it. So nothing here is a yes or no. Setting this up makes a private key inside the
//! security chip (TPM), which Windows uses only after Hello says yes. What it signs becomes the key that
//! unwraps the vault key. Without that signature, the file below is only noise.
//!
//! With the stick, the chip signs without asking (`chip.rs`), and the secret on the stick goes into the key too.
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
use crate::paths::{hello_path, stick_path};
use crate::stick::{self, PluggedIn, StickSecret};
use crate::{chip, dpapi, header};

/// After this many days the Master Password is needed once.
pub const MASTER_PASSWORD_DAYS: i64 = 14;
const VERSION: u32 = 1;
const KEY_LABEL: &[u8] = b"ahiram-hello-key-v1";
const STICK_KEY_LABEL: &[u8] = b"ahiram-stick-key-v1";

/// The ways to open the vault without the Master Password.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Way {
    Hello,
    Stick,
}

impl Way {
    pub const ALL: [Way; 2] = [Way::Hello, Way::Stick];

    fn path(self, data_dir: &Path) -> std::path::PathBuf {
        match self {
            Way::Hello => hello_path(data_dir),
            Way::Stick => stick_path(data_dir),
        }
    }

    fn name(self) -> &'static str {
        match self {
            Way::Hello => "Windows Hello",
            Way::Stick => "the USB stick",
        }
    }
}

/// What is kept on disk, and that only encrypted for this Windows user (DPAPI).
#[derive(Serialize, Deserialize)]
struct HelloFile {
    version: u32,
    challenge_hex: String,
    #[serde(flatten)]
    now: Wrapped,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    stick: Option<StickPart>,
}

/// The vault key, wrapped with what the chip signs and, if there is one, the secret on the stick.
#[derive(Clone, Serialize, Deserialize)]
struct Wrapped {
    salt_hex: String,
    nonce_hex: String,
    wrapped_dek_hex: String,
}

#[derive(Serialize, Deserialize)]
struct StickPart {
    id: String,
    /// How often the secret was replaced. A stick that is behind holds an old copy.
    count: u64,
    /// The next secret, until it is certain that the stick has it. Both work until then.
    next: Option<Wrapped>,
}

/// What has to be signed, and how often the vault had been locked when that was asked.
pub struct Ticket {
    pub way: Way,
    pub key_name: String,
    pub challenge: Vec<u8>,
    pub(crate) locks: u64,
    /// When setting up, the new secret. When opening, all that the plugged-in sticks have for this vault.
    pub stick: Vec<StickSecret>,
}

/// The name of this vault's key in Windows. It depends on the folder, so a test vault can't replace the real one's key.
pub fn key_name(data_dir: &Path, way: Way) -> String {
    let hash = Sha256::digest(data_dir.to_string_lossy().to_lowercase().as_bytes());
    format!("Ahiram-{}{}", hex::encode(&hash[..8]), if way == Way::Stick { "-stick" } else { "" })
}

pub fn new_challenge() -> Vec<u8> {
    crypto::random_bytes(32)
}

pub fn is_on(data_dir: &Path, way: Way) -> bool {
    way.path(data_dir).exists()
}

pub fn password_due(last_master_password_at: i64, now: i64) -> bool {
    // A clock that was turned back counts as due too.
    now < last_master_password_at || now - last_master_password_at >= MASTER_PASSWORD_DAYS * 86_400
}

/// The one-step key derivation of NIST SP 800-56C, with HMAC-SHA256.
fn key_from_signature(signature: &[u8], stick: Option<&StickSecret>, salt: &[u8]) -> AppResult<VaultKey> {
    if signature.len() < 32 {
        return Err(AppError::msg("The security chip gave no usable answer"));
    }
    let mut mac = <Hmac<Sha256> as Mac>::new_from_slice(salt).map_err(|_| AppError::msg("Invalid key length"))?;
    mac.update(&1u32.to_be_bytes());
    mac.update(signature);
    match stick {
        Some(stick) => {
            mac.update(&stick.key_part());
            mac.update(STICK_KEY_LABEL);
        }
        None => mac.update(KEY_LABEL),
    }
    let mut out = mac.finalize().into_bytes();
    let key = VaultKey::from_slice(&out);
    out.as_mut_slice().zeroize();
    key
}

/// Ties the wrapped key to its vault and its challenge.
fn bound_to(vault_id: &str, challenge: &[u8]) -> Vec<u8> {
    [b"ahiram-hello-wrap-v1".as_slice(), challenge, vault_id.as_bytes()].concat()
}

fn wrap(vault_id: &str, challenge: &[u8], signature: &[u8], stick: Option<&StickSecret>, dek: &VaultKey) -> AppResult<Wrapped> {
    let salt = crypto::random_bytes(32);
    let key = key_from_signature(signature, stick, &salt)?;
    let (nonce, wrapped) = crypto::encrypt(&key, &dek.0, &bound_to(vault_id, challenge))?;
    Ok(Wrapped { salt_hex: hex::encode(salt), nonce_hex: hex::encode(nonce), wrapped_dek_hex: hex::encode(wrapped) })
}

fn store(data_dir: &Path, file: &HelloFile) -> AppResult<()> {
    let way = if file.stick.is_some() { Way::Stick } else { Way::Hello };
    header::write_file_durable(&way.path(data_dir), &dpapi::protect(&serde_json::to_vec(file)?)?)
}

pub fn save(data_dir: &Path, vault_id: &str, ticket: &Ticket, signature: &[u8], dek: &VaultKey) -> AppResult<()> {
    let (challenge, stick) = (&ticket.challenge, ticket.stick.first());
    if stick.is_some() != (ticket.way == Way::Stick) {
        return Err(AppError::msg("Choose a USB stick first"));
    }
    store(data_dir, &HelloFile {
        version: VERSION,
        challenge_hex: hex::encode(challenge),
        now: wrap(vault_id, challenge, signature, stick, dek)?,
        stick: stick.map(|s| StickPart { id: s.id.clone(), count: s.count, next: None }),
    })
}

fn damaged() -> AppError {
    AppError::msg("The file for this login can't be read. Use your Master Password, then turn this login off and on again in Settings.")
}

fn load(data_dir: &Path, way: Way) -> AppResult<HelloFile> {
    let blob = fs::read(way.path(data_dir)).map_err(|_| AppError::msg(format!("Opening with {} is not turned on for this vault", way.name())))?;
    let plain = dpapi::unprotect(&blob).map_err(|_| damaged())?;
    let file: HelloFile = serde_json::from_slice(&plain).map_err(|_| damaged())?;
    if file.version != VERSION || file.stick.is_some() != (way == Way::Stick) {
        return Err(damaged());
    }
    Ok(file)
}

pub fn challenge(data_dir: &Path, way: Way) -> AppResult<Vec<u8>> {
    hex::decode(load(data_dir, way)?.challenge_hex).map_err(|_| damaged())
}

/// Which stick opens this vault, if one does.
pub fn stick_id(data_dir: &Path) -> Option<String> {
    load(data_dir, Way::Stick).ok()?.stick.map(|stick| stick.id)
}

/// The stick was pulled out before it got its new secret, so the one before it still works too.
pub fn stick_is_behind(data_dir: &Path) -> bool {
    load(data_dir, Way::Stick).ok().and_then(|file| file.stick).is_some_and(|stick| stick.next.is_some())
}

/// Adds what the plugged-in sticks have for this vault. Says no if that is only an older code: either this is a copy, or
/// the newest code couldn't be read this time.
pub fn find_stick(ticket: &mut Ticket, data_dir: &Path, drives: &[stick::Drive]) -> AppResult<bool> {
    let part = load(data_dir, Way::Stick)?.stick.ok_or_else(damaged)?;
    ticket.stick = stick::read(drives, &part.id);
    if ticket.stick.iter().any(|stick| stick.count >= part.count) {
        return Ok(true);
    }
    let all_lost = ticket.stick.is_empty() && stick::is_in(drives, &part.id);
    Err(AppError::msg(if all_lost || stick::is_damaged(drives, &part.id, part.count) {
        "The code on your USB stick is damaged. The stick may be wearing out. Use your Master Password, then set up a stick again in Settings."
    } else if !ticket.stick.is_empty() {
        return Ok(false); // `open` says what that means
    } else if drives.is_empty() {
        "Plug in your USB stick, or use your Master Password."
    } else {
        "The USB stick that is plugged in has no code for this vault. If it's the right one, it lost the code and may be wearing out. Use your Master Password, then set up a stick again in Settings."
    }))
}

fn unwrap(wrapped: &Wrapped, bound: &[u8], signature: &[u8], stick: Option<&StickSecret>) -> AppResult<Option<VaultKey>> {
    let part = |text: &str| hex::decode(text).map_err(|_| damaged());
    let key = key_from_signature(signature, stick, &part(&wrapped.salt_hex)?)?;
    match crypto::decrypt(&key, &part(&wrapped.nonce_hex)?, &part(&wrapped.wrapped_dek_hex)?, bound).map(Zeroizing::new) {
        Ok(plain) => VaultKey::from_slice(&plain).map(Some),
        Err(_) => Ok(None),
    }
}

/// The vault key, and the stick that gave it, if one did.
pub fn open(data_dir: &Path, vault_id: &str, ticket: &Ticket, signature: &[u8]) -> AppResult<(VaultKey, Option<PluggedIn>)> {
    let sticks = &ticket.stick;
    let file = load(data_dir, ticket.way)?;
    let bound = bound_to(vault_id, &hex::decode(&file.challenge_hex).map_err(|_| damaged())?);
    let Some(part) = &file.stick else {
        return unwrap(&file.now, &bound, signature, None)?.map(|dek| (dek, None)).ok_or_else(|| {
            AppError::msg("Windows Hello couldn't open this vault. Use your Master Password, then turn Windows Hello off and on again in Settings.")
        });
    };
    if let Some((stick, _, dek)) = match_stick(&file.now, part, &bound, signature, sticks)? {
        return Ok((dek, Some(stick.plugged_in())));
    }
    let newest = sticks.iter().filter(|s| s.id == part.id).map(|s| s.count).max();
    Err(AppError::msg(match newest {
        None => "Plug in your USB stick, or use your Master Password.",
        Some(count) if count < part.count => {
            "This USB stick holds an old code. Someone may have used a copy of it, unless you put old files back on it yourself. Use your Master Password, then turn the stick off in Settings and set it up again."
        }
        Some(_) => "This USB stick doesn't open the vault. It may be a copy. Use your Master Password, then set the stick up again in Settings.",
    }))
}

/// The secret that works, what it unwrapped, and the vault key.
fn match_stick<'a>(now: &'a Wrapped, part: &'a StickPart, bound: &[u8], signature: &[u8], sticks: &'a [StickSecret]) -> AppResult<Option<(&'a StickSecret, &'a Wrapped, VaultKey)>> {
    for stick in sticks.iter().filter(|s| s.id == part.id) {
        for wrapped in part.next.iter().chain([now]) {
            if let Some(dek) = unwrap(wrapped, bound, signature, Some(stick))? {
                return Ok(Some((stick, wrapped, dek)));
            }
        }
    }
    Ok(None)
}

/// After the vault was opened with a stick: prepares a new secret for it. The old one keeps working until `settle_stick`,
/// so pulling the stick out at any moment is fine. Write the answer to the stick without holding the vault.
pub fn renew_stick(data_dir: &Path, vault_id: &str, signature: &[u8], sticks: &[StickSecret]) -> AppResult<Option<StickSecret>> {
    let file = load(data_dir, Way::Stick)?;
    let Some(part) = &file.stick else { return Ok(None) };
    let challenge = hex::decode(&file.challenge_hex).map_err(|_| damaged())?;
    let Some((used, wrapped, dek)) = match_stick(&file.now, part, &bound_to(vault_id, &challenge), signature, sticks)? else {
        return Ok(None);
    };
    let fresh = used.following();
    let next = Some(wrap(vault_id, &challenge, signature, Some(&fresh), &dek)?);
    let stick = Some(StickPart { id: part.id.clone(), count: used.count, next });
    store(data_dir, &HelloFile { version: file.version, challenge_hex: file.challenge_hex.clone(), now: wrapped.clone(), stick })?;
    Ok(Some(fresh))
}

/// The stick has its new secret, so the old one stops working, and every copy of it too.
pub fn settle_stick(data_dir: &Path, fresh: &StickSecret) -> AppResult<()> {
    let mut file = load(data_dir, Way::Stick)?;
    let Some(part) = file.stick.as_mut().filter(|p| p.id == fresh.id && p.count.wrapping_add(1) == fresh.count) else { return Ok(()) };
    let Some(next) = part.next.take() else { return Ok(()) };
    part.count = fresh.count;
    file.now = next;
    store(data_dir, &file)
}

/// Turns every way off. Tries both, also when the first one fails.
pub fn forget_all(data_dir: &Path) -> AppResult<()> {
    Way::ALL.map(|way| forget(data_dir, way)).into_iter().collect()
}

/// Turns it off: the file goes first, then the key in Windows, so that an old copy of the file is useless too.
pub fn forget(data_dir: &Path, way: Way) -> AppResult<()> {
    let path = way.path(data_dir);
    if !path.exists() {
        return Ok(());
    }
    fs::remove_file(path)?;
    if !pretend() {
        let name = key_name(data_dir, way);
        match way {
            Way::Hello => drop(std::thread::spawn(move || system::delete_key(&name))),
            Way::Stick => chip::delete_key(&name),
        }
    }
    Ok(())
}

/// Whether this PC can do it safely. The error says what is missing. Without the chip, Windows keeps the key in a file,
/// where a stolen disk allows guessing the PIN without limit.
pub fn check_pc(way: Way) -> AppResult<()> {
    if pretend() {
        return Ok(());
    }
    if !chip::is_here() {
        return Err(AppError::msg(format!("This PC has no active security chip (TPM 2.0), so {} would not be safe enough for a vault.", way.name())));
    }
    match way {
        Way::Hello => system::check_pc(),
        Way::Stick => Ok(()),
    }
}

/// Makes this vault's key, replacing an older one. For Hello, Windows asks the person.
pub fn create_key(ticket: &Ticket) -> AppResult<()> {
    let name = &ticket.key_name;
    if pretend() {
        return Ok(());
    }
    if ticket.way == Way::Stick {
        return chip::create_key(name);
    }
    let _only = OnePrompt::start()?;
    system::create_key(name)
}

/// Signs. For Hello, Windows asks the person first. Never call this while holding the vault: it can take minutes.
pub fn sign(ticket: &Ticket) -> AppResult<Zeroizing<Vec<u8>>> {
    let (name, challenge) = (&ticket.key_name, &ticket.challenge);
    if pretend() {
        return Ok(Zeroizing::new(Sha256::digest([name.as_bytes(), challenge].concat()).to_vec()));
    }
    if ticket.way == Way::Stick {
        return chip::sign(name, challenge);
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

    pub fn check_pc() -> AppResult<()> {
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

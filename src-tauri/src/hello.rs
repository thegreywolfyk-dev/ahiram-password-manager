use std::fs;
use std::path::Path;

use crate::error::{AppError, AppResult};
use crate::models::HelloStatus;
use crate::paths::{hello_key_path, secret_key_path};

pub fn current_boot_id() -> i64 {
    #[cfg(windows)]
    {
        let uptime_ms = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() };
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs() as i64;
        now - (uptime_ms / 1000) as i64
    }
    #[cfg(not(windows))]
    {
        0
    }
}

pub fn status(data_dir: &Path, enabled_setting: bool) -> HelloStatus {
    let available = hello_available();
    let enabled = enabled_setting && hello_key_path(data_dir).exists();
    let message = if available {
        if enabled {
            "Windows Hello unlock is enabled. Hello only confirms it is you; the vault key stays DPAPI-wrapped and is never derived from a PIN or biometric.".into()
        } else {
            "Windows Hello is available. It will confirm your identity, then Strongbox unwraps a DPAPI-protected vault key.".into()
        }
    } else {
        "Windows Hello is not available here. Master Password unlock still works.".into()
    };
    HelloStatus {
        available,
        enabled,
        message,
    }
}

pub fn store_secret_key(data_dir: &Path, secret_key: &str) -> AppResult<()> {
    let protected = protect(secret_key.as_bytes())?;
    fs::write(secret_key_path(data_dir), protected)?;
    Ok(())
}

pub fn load_secret_key(data_dir: &Path) -> AppResult<Option<String>> {
    let path = secret_key_path(data_dir);
    if !path.exists() {
        return Ok(None);
    }
    let blob = fs::read(path)?;
    let plain = unprotect(&blob)?;
    let text = String::from_utf8(plain).map_err(|_| AppError::msg("Stored Secret Key is corrupt"))?;
    Ok(Some(text))
}

pub fn enable_hello(data_dir: &Path, vault_key: &[u8]) -> AppResult<()> {
    if !hello_available() {
        return Err(AppError::msg("Windows Hello is not available on this PC"));
    }
    if !verify_hello("Enable Windows Hello unlock for Strongbox")? {
        return Err(AppError::msg("Windows Hello verification was cancelled"));
    }
    let protected = protect(vault_key)?;
    fs::write(hello_key_path(data_dir), protected)?;
    Ok(())
}

pub fn disable_hello(data_dir: &Path) -> AppResult<()> {
    let path = hello_key_path(data_dir);
    if path.exists() {
        fs::remove_file(path)?;
    }
    Ok(())
}

pub fn unlock_with_hello(data_dir: &Path) -> AppResult<Vec<u8>> {
    let path = hello_key_path(data_dir);
    if !path.exists() {
        return Err(AppError::msg("Windows Hello unlock is not enabled"));
    }
    if !verify_hello("Unlock Strongbox")? {
        return Err(AppError::msg("Windows Hello verification failed"));
    }
    let blob = fs::read(path)?;
    unprotect(&blob)
}

#[cfg(windows)]
pub fn hello_available() -> bool {
    windows_hello::available()
}

#[cfg(windows)]
pub fn verify_hello(message: &str) -> AppResult<bool> {
    windows_hello::verify(message)
}

#[cfg(windows)]
pub fn windows_dpapi_protect(data: &[u8]) -> AppResult<Vec<u8>> {
    windows_hello::dpapi_protect(data)
}

#[cfg(windows)]
pub fn windows_dpapi_unprotect(data: &[u8]) -> AppResult<Vec<u8>> {
    windows_hello::dpapi_unprotect(data)
}

#[cfg(windows)]
fn protect(data: &[u8]) -> AppResult<Vec<u8>> {
    windows_dpapi_protect(data)
}

#[cfg(windows)]
fn unprotect(data: &[u8]) -> AppResult<Vec<u8>> {
    windows_dpapi_unprotect(data)
}

#[cfg(not(windows))]
pub fn hello_available() -> bool {
    false
}

#[cfg(not(windows))]
pub fn verify_hello(_message: &str) -> AppResult<bool> {
    Ok(false)
}

#[cfg(not(windows))]
fn protect(data: &[u8]) -> AppResult<Vec<u8>> {
    // Test / non-Windows fallback: store a marked blob. Production builds are Windows.
    let mut out = b"PLAINTEST:".to_vec();
    out.extend_from_slice(data);
    Ok(out)
}

#[cfg(not(windows))]
fn unprotect(data: &[u8]) -> AppResult<Vec<u8>> {
    data.strip_prefix(b"PLAINTEST:")
        .map(|s| s.to_vec())
        .ok_or_else(|| AppError::msg("Could not unprotect local secret"))
}

#[cfg(windows)]
mod windows_hello {
    use super::*;
    use windows::core::HSTRING;
    use windows::Security::Credentials::UI::{
        UserConsentVerificationResult, UserConsentVerifier, UserConsentVerifierAvailability,
    };
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPT_INTEGER_BLOB,
    };

    pub fn available() -> bool {
        match UserConsentVerifier::CheckAvailabilityAsync() {
            Ok(op) => match op.get() {
                Ok(UserConsentVerifierAvailability::Available) => true,
                _ => false,
            },
            Err(_) => false,
        }
    }

    pub fn verify(message: &str) -> AppResult<bool> {
        if !available() {
            return Ok(false);
        }
        let op = UserConsentVerifier::RequestVerificationAsync(&HSTRING::from(message))
            .map_err(|e| AppError::msg(format!("Windows Hello request failed: {e}")))?;
        let result = op
            .get()
            .map_err(|e| AppError::msg(format!("Windows Hello verification failed: {e}")))?;
        Ok(result == UserConsentVerificationResult::Verified)
    }

    pub fn dpapi_protect(data: &[u8]) -> AppResult<Vec<u8>> {
        unsafe {
            let mut input = CRYPT_INTEGER_BLOB {
                cbData: data.len() as u32,
                pbData: data.as_ptr() as *mut u8,
            };
            let mut output = CRYPT_INTEGER_BLOB::default();
            CryptProtectData(&mut input, None, None, None, None, 0, &mut output)
                .map_err(|e| AppError::msg(format!("DPAPI protect failed: {e}")))?;
            let slice = std::slice::from_raw_parts(output.pbData, output.cbData as usize);
            let bytes = slice.to_vec();
            let _ = LocalFree(HLOCAL(output.pbData as *mut _));
            Ok(bytes)
        }
    }

    pub fn dpapi_unprotect(data: &[u8]) -> AppResult<Vec<u8>> {
        unsafe {
            let mut input = CRYPT_INTEGER_BLOB {
                cbData: data.len() as u32,
                pbData: data.as_ptr() as *mut u8,
            };
            let mut output = CRYPT_INTEGER_BLOB::default();
            CryptUnprotectData(&mut input, None, None, None, None, 0, &mut output)
                .map_err(|e| AppError::msg(format!("DPAPI unprotect failed: {e}")))?;
            let slice = std::slice::from_raw_parts(output.pbData, output.cbData as usize);
            let bytes = slice.to_vec();
            let _ = LocalFree(HLOCAL(output.pbData as *mut _));
            Ok(bytes)
        }
    }
}

#[cfg(all(test, windows))]
mod tests {
    use super::*;

    #[test]
    fn dpapi_blob_does_not_contain_plaintext_secret() {
        let secret = b"A3-TESTSECRETKEYVALUE0000000001";
        let blob = windows_hello::dpapi_protect(secret).unwrap();
        assert!(!blob.windows(secret.len()).any(|w| w == secret));
        let plain = windows_hello::dpapi_unprotect(&blob).unwrap();
        assert_eq!(plain, secret);
    }

    #[test]
    fn hello_availability_check_does_not_panic_in_vm() {
        let _ = windows_hello::available();
    }
}

use std::fs;
use std::path::Path;

use crate::error::{AppError, AppResult};
use crate::paths::secret_key_path;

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

#[cfg(windows)]
pub fn windows_dpapi_protect(data: &[u8]) -> AppResult<Vec<u8>> {
    windows_dpapi::dpapi_protect(data)
}

#[cfg(windows)]
pub fn windows_dpapi_unprotect(data: &[u8]) -> AppResult<Vec<u8>> {
    windows_dpapi::dpapi_unprotect(data)
}

#[cfg(windows)]
pub(crate) fn protect(data: &[u8]) -> AppResult<Vec<u8>> {
    windows_dpapi_protect(data)
}

#[cfg(windows)]
pub(crate) fn unprotect(data: &[u8]) -> AppResult<Vec<u8>> {
    windows_dpapi_unprotect(data)
}

#[cfg(not(windows))]
pub(crate) fn protect(data: &[u8]) -> AppResult<Vec<u8>> {
    let mut out = b"PLAINTEST:".to_vec();
    out.extend_from_slice(data);
    Ok(out)
}

#[cfg(not(windows))]
pub(crate) fn unprotect(data: &[u8]) -> AppResult<Vec<u8>> {
    data.strip_prefix(b"PLAINTEST:")
        .map(|s| s.to_vec())
        .ok_or_else(|| AppError::msg("Could not unprotect local secret"))
}

#[cfg(windows)]
mod windows_dpapi {
    use super::*;
    use windows::Win32::Foundation::{LocalFree, HLOCAL};
    use windows::Win32::Security::Cryptography::{
        CryptProtectData, CryptUnprotectData, CRYPT_INTEGER_BLOB,
    };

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
        let blob = windows_dpapi::dpapi_protect(secret).unwrap();
        assert!(!blob.windows(secret.len()).any(|w| w == secret));
        let plain = windows_dpapi::dpapi_unprotect(&blob).unwrap();
        assert_eq!(plain, secret);
    }
}

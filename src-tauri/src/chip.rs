//! A private key in the security chip (TPM 2.0) that signs without asking anyone.
//!
//! The USB stick uses it. The key can't leave the chip, so a stick and a copy of the disk are no use on another PC.
//! It is no check of who sits here: every program of this Windows user may ask the chip to sign.

#[cfg(not(windows))]
pub use elsewhere::*;
#[cfg(windows)]
pub use system::*;

#[cfg(not(windows))]
mod elsewhere {
    use crate::error::{AppError, AppResult};
    use zeroize::Zeroizing;

    fn no() -> AppError {
        AppError::msg("The security chip needs Windows")
    }
    pub fn is_here() -> bool {
        false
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
    use crate::error::{AppError, AppResult};
    use sha2::{Digest, Sha256};
    use windows::core::{Result, HSTRING};
    use windows::Win32::Security::Cryptography::{
        NCryptCreatePersistedKey, NCryptDeleteKey, NCryptFinalizeKey, NCryptFreeObject, NCryptOpenKey, NCryptOpenStorageProvider,
        NCryptSetProperty, NCryptSignHash, BCRYPT_PKCS1_PADDING_INFO, BCRYPT_SHA256_ALGORITHM, CERT_KEY_SPEC, MS_PLATFORM_CRYPTO_PROVIDER,
        NCRYPT_ALLOW_SIGNING_FLAG, NCRYPT_HANDLE, NCRYPT_KEY_HANDLE, NCRYPT_KEY_USAGE_PROPERTY, NCRYPT_LENGTH_PROPERTY,
        NCRYPT_OVERWRITE_KEY_FLAG, NCRYPT_PAD_PKCS1_FLAG, NCRYPT_PROV_HANDLE, NCRYPT_RSA_ALGORITHM, NCRYPT_SILENT_FLAG,
    };
    use windows::Win32::System::TpmBaseServices::{Tbsi_GetDeviceInfo, TPM_DEVICE_INFO, TPM_VERSION_20};
    use zeroize::Zeroizing;

    /// Gives a handle back to Windows when it is no longer used.
    struct Handle(NCRYPT_HANDLE);

    impl Drop for Handle {
        fn drop(&mut self) {
            let _ = unsafe { NCryptFreeObject(self.0) };
        }
    }

    struct Key {
        handle: Handle,
        _chip: Handle,
    }

    impl Key {
        fn raw(&self) -> NCRYPT_KEY_HANDLE {
            NCRYPT_KEY_HANDLE(self.handle.0 .0)
        }
    }

    fn failed(err: windows::core::Error) -> AppError {
        AppError::msg(format!("The security chip didn't work: {}", err.message()))
    }

    pub fn is_here() -> bool {
        let mut info = TPM_DEVICE_INFO { structVersion: 1, ..Default::default() };
        let size = std::mem::size_of::<TPM_DEVICE_INFO>() as u32;
        unsafe { Tbsi_GetDeviceInfo(size, &mut info as *mut _ as *mut _) == 0 && info.tpmVersion == TPM_VERSION_20 }
    }

    fn chip() -> Result<(Handle, NCRYPT_PROV_HANDLE)> {
        let mut raw = NCRYPT_PROV_HANDLE::default();
        unsafe { NCryptOpenStorageProvider(&mut raw, MS_PLATFORM_CRYPTO_PROVIDER, 0)? };
        Ok((Handle(NCRYPT_HANDLE(raw.0)), raw))
    }

    fn open(name: &str) -> Result<Key> {
        let (chip, raw_chip) = chip()?;
        let mut raw = NCRYPT_KEY_HANDLE::default();
        unsafe { NCryptOpenKey(raw_chip, &mut raw, &HSTRING::from(name), CERT_KEY_SPEC(0), NCRYPT_SILENT_FLAG)? };
        Ok(Key { handle: Handle(NCRYPT_HANDLE(raw.0)), _chip: chip })
    }

    /// Makes the key, replacing an older one with this name. Exporting is not allowed unless asked for, and it isn't.
    pub fn create_key(name: &str) -> AppResult<()> {
        (|| {
            let (chip, raw_chip) = chip()?;
            let mut raw = NCRYPT_KEY_HANDLE::default();
            let name = HSTRING::from(name);
            unsafe { NCryptCreatePersistedKey(raw_chip, &mut raw, NCRYPT_RSA_ALGORITHM, &name, CERT_KEY_SPEC(0), NCRYPT_OVERWRITE_KEY_FLAG)? };
            let key = Key { handle: Handle(NCRYPT_HANDLE(raw.0)), _chip: chip };
            unsafe {
                NCryptSetProperty(key.handle.0, NCRYPT_LENGTH_PROPERTY, &2048u32.to_le_bytes(), NCRYPT_SILENT_FLAG)?;
                NCryptSetProperty(key.handle.0, NCRYPT_KEY_USAGE_PROPERTY, &NCRYPT_ALLOW_SIGNING_FLAG.to_le_bytes(), NCRYPT_SILENT_FLAG)?;
                NCryptFinalizeKey(key.raw(), NCRYPT_SILENT_FLAG)
            }
        })()
        .map_err(failed)?;
        // The signature becomes a key, so the same question must always get the same answer.
        let question = crate::crypto::random_bytes(32);
        if *sign(name, &question)? != *sign(name, &question)? {
            return Err(AppError::msg("The security chip of this PC can't be used for this"));
        }
        Ok(())
    }

    pub fn sign(name: &str, challenge: &[u8]) -> AppResult<Zeroizing<Vec<u8>>> {
        let key = open(name).map_err(|_| {
            AppError::msg("The security chip no longer has the key for your USB stick. Use your Master Password, then set the stick up again in Settings.")
        })?;
        let hash = Sha256::digest(challenge);
        let padding = BCRYPT_PKCS1_PADDING_INFO { pszAlgId: BCRYPT_SHA256_ALGORITHM };
        let mut signature = Zeroizing::new(vec![0u8; 512]);
        let mut size = 0u32;
        unsafe {
            let how = NCRYPT_PAD_PKCS1_FLAG | NCRYPT_SILENT_FLAG;
            NCryptSignHash(key.raw(), Some(&padding as *const _ as *const _), &hash, Some(signature.as_mut_slice()), &mut size, how).map_err(failed)?;
        }
        signature.truncate(size as usize);
        Ok(signature)
    }

    pub fn delete_key(name: &str) {
        if let Ok(key) = open(name) {
            // Deleting also gives the handle back, but only if it works.
            if unsafe { NCryptDeleteKey(key.raw(), 0) }.is_ok() {
                std::mem::forget(key.handle);
            }
        }
    }
}

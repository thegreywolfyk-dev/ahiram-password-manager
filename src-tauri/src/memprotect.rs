use zeroize::Zeroize;

use crate::crypto::VaultKey;

/// Holds the Data Encryption Key in RAM and asks Windows to keep those pages out of the page file.
pub struct LockedDek {
    key: VaultKey,
    locked: bool,
}

impl LockedDek {
    pub fn new(key: VaultKey) -> Self {
        let mut locked_key = Self { key, locked: false };
        locked_key.locked = lock_bytes(locked_key.key.0.as_mut_ptr(), locked_key.key.0.len());
        locked_key
    }

    pub fn key(&self) -> &VaultKey {
        &self.key
    }

    pub fn expose(&self) -> &[u8; 32] {
        &self.key.0
    }
}

impl Drop for LockedDek {
    fn drop(&mut self) {
        if self.locked {
            unlock_bytes(self.key.0.as_mut_ptr(), self.key.0.len());
            self.locked = false;
        }
        self.key.0.zeroize();
    }
}

#[cfg(windows)]
fn lock_bytes(ptr: *mut u8, len: usize) -> bool {
    unsafe { windows::Win32::System::Memory::VirtualLock(ptr as *const _, len).is_ok() }
}

#[cfg(windows)]
fn unlock_bytes(ptr: *mut u8, len: usize) {
    unsafe {
        let _ = windows::Win32::System::Memory::VirtualUnlock(ptr as *const _, len);
    }
}

#[cfg(not(windows))]
fn lock_bytes(_ptr: *mut u8, _len: usize) -> bool {
    false
}

#[cfg(not(windows))]
fn unlock_bytes(_ptr: *mut u8, _len: usize) {}

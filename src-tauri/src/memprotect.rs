use zeroize::Zeroize;

use crate::crypto::VaultKey;

/// Holds the Data Encryption Key in a fixed heap allocation, then asks Windows to keep
/// those pages out of the page file. The Box is created before VirtualLock so the
/// protected address cannot move when LockedDek itself is moved.
pub struct LockedDek {
    key: Box<VaultKey>,
    locked: bool,
}

impl LockedDek {
    pub fn new(key: VaultKey) -> Self {
        let mut boxed = Box::new(key);
        let locked = lock_bytes(boxed.0.as_mut_ptr(), boxed.0.len());
        Self { key: boxed, locked }
    }

    pub fn key(&self) -> &VaultKey {
        &self.key
    }

    pub fn expose(&self) -> &[u8; 32] {
        &self.key.0
    }

    pub fn key_ptr(&self) -> *const u8 {
        self.key.0.as_ptr()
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locked_dek_stays_at_the_boxed_address_after_moves() {
        let locked = LockedDek::new(VaultKey::generate());
        let first = locked.key_ptr();
        let moved = locked;
        assert_eq!(first, moved.key_ptr(), "VirtualLock must cover the final DEK address");
    }
}

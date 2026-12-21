use std::sync::atomic::{AtomicU64, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use sha2::{Digest, Sha256};
use zeroize::Zeroize;

use crate::error::{AppError, AppResult};

static COPY_GENERATION: AtomicU64 = AtomicU64::new(0);
static LAST_SECRET_HASH: Mutex<Option<[u8; 32]>> = Mutex::new(None);
const CLIPBOARD_RETRY_FOR: Duration = Duration::from_secs(5);
const CLIPBOARD_RETRY_EVERY: Duration = Duration::from_millis(50);

fn with_clipboard_retry<T>(mut op: impl FnMut() -> AppResult<T>) -> AppResult<T> {
    let started = Instant::now();
    loop {
        match op() {
            Ok(value) => return Ok(value),
            Err(err) => {
                if started.elapsed() >= CLIPBOARD_RETRY_FOR {
                    return Err(err);
                }
                thread::sleep(CLIPBOARD_RETRY_EVERY);
            }
        }
    }
}

pub fn hash_clipboard_text(value: &str) -> [u8; 32] {
    let digest = Sha256::digest(value.as_bytes());
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    out
}

pub fn should_clear_clipboard(current: &str, expected_hash: &[u8; 32]) -> bool {
    hash_clipboard_text(current) == *expected_hash
}

pub fn copy_secret(value: &str, clear_after_secs: u32) -> AppResult<()> {
    set_clipboard(value)?;
    let expected_hash = hash_clipboard_text(value);
    {
        let mut last = LAST_SECRET_HASH.lock();
        *last = Some(expected_hash);
    }
    let generation = COPY_GENERATION.fetch_add(1, Ordering::SeqCst) + 1;
    let wait = clear_after_secs.max(1);
    thread::spawn(move || {
        thread::sleep(Duration::from_secs(wait as u64));
        if COPY_GENERATION.load(Ordering::SeqCst) != generation {
            return;
        }
        if let Ok(current) = with_clipboard_retry(get_clipboard) {
            // Never wipe newer text the user copied after the secret.
            if should_clear_clipboard(&current, &expected_hash) {
                let _ = with_clipboard_retry(|| set_clipboard(""));
            }
        }
        let mut last = LAST_SECRET_HASH.lock();
        if let Some(prev) = last.as_mut() {
            prev.zeroize();
        }
        *last = None;
    });
    Ok(())
}

pub fn copy_plain(value: &str) -> AppResult<()> {
    set_clipboard(value)
}

pub fn read_clipboard_text() -> AppResult<String> {
    get_clipboard()
}

pub fn clipboard_history_exclusion_formats_present() -> AppResult<bool> {
    #[cfg(windows)]
    {
        windows_clipboard::history_exclusion_formats_present()
    }
    #[cfg(not(windows))]
    {
        Ok(false)
    }
}

/// Put something on the clipboard that is not text, as copying a picture does.
#[cfg(windows)]
#[doc(hidden)]
pub fn replace_with_non_text_for_tests() -> AppResult<()> {
    windows_clipboard::set_non_text()
}

/// Hold the clipboard open so tests can prove the retry path waits and then succeeds.
#[cfg(windows)]
pub fn hold_clipboard_open_for_tests(hold_for: Duration) -> AppResult<()> {
    windows_clipboard::hold_open(hold_for)
}

/// Clear a copied secret without making the caller wait. If another program is using the
/// clipboard, a background thread keeps trying.
pub fn clear_copied_secret_without_waiting() {
    if clear_copied_secret(|op| op()).is_err() {
        thread::spawn(|| {
            let _ = clear_copied_secret_if_unchanged();
        });
    }
}

/// Clear a copied secret, waiting up to a few seconds for a busy clipboard.
pub fn clear_copied_secret_if_unchanged() -> AppResult<()> {
    clear_copied_secret(|op| with_clipboard_retry(op))
}

fn clear_copied_secret(attempt: impl Fn(&mut dyn FnMut() -> AppResult<()>) -> AppResult<()>) -> AppResult<()> {
    let expected = {
        let last = LAST_SECRET_HASH.lock();
        *last
    };
    let Some(expected_hash) = expected else {
        return Ok(());
    };
    attempt(&mut || {
        if should_clear_clipboard(&get_clipboard()?, &expected_hash) {
            set_clipboard("")?;
        }
        Ok(())
    })?;
    let mut last = LAST_SECRET_HASH.lock();
    // A newer secret may have been copied meanwhile. It has its own timer.
    if *last == Some(expected_hash) {
        if let Some(prev) = last.as_mut() {
            prev.zeroize();
        }
        *last = None;
        COPY_GENERATION.fetch_add(1, Ordering::SeqCst);
    }
    Ok(())
}

#[cfg(windows)]
fn set_clipboard(value: &str) -> AppResult<()> {
    windows_clipboard::set_text(value, true)
}

#[cfg(windows)]
fn get_clipboard() -> AppResult<String> {
    windows_clipboard::get_text()
}

#[cfg(not(windows))]
fn set_clipboard(_value: &str) -> AppResult<()> {
    Err(AppError::msg("Clipboard is only implemented on Windows in v1"))
}

#[cfg(not(windows))]
fn get_clipboard() -> AppResult<String> {
    Ok(String::new())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clipboard_clear_only_when_hash_matches() {
        let secret = "copied-secret-value";
        let hash = hash_clipboard_text(secret);
        assert!(should_clear_clipboard(secret, &hash));
        assert!(!should_clear_clipboard("user copied something newer", &hash));
    }
}

#[cfg(windows)]
mod windows_clipboard {
    use super::*;
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;
    use windows::core::PCWSTR;
    use windows::Win32::Foundation::{HANDLE, HWND};
    use windows::Win32::System::DataExchange::{
        CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, RegisterClipboardFormatW,
        SetClipboardData,
    };
    use windows::Win32::System::Memory::{GlobalAlloc, GlobalLock, GlobalUnlock, GMEM_MOVEABLE};
    use windows::Win32::System::Ole::CF_UNICODETEXT;

    fn wide(s: &str) -> Vec<u16> {
        OsStr::new(s).encode_wide().chain(std::iter::once(0)).collect()
    }

    pub fn set_text(value: &str, exclude_history: bool) -> AppResult<()> {
        unsafe {
            OpenClipboard(HWND(ptr::null_mut())).map_err(|e| AppError::msg(format!("OpenClipboard failed: {e}")))?;
            let result = (|| {
                EmptyClipboard().map_err(|e| AppError::msg(format!("EmptyClipboard failed: {e}")))?;
                let utf16 = wide(value);
                let bytes = utf16.len() * 2;
                let hmem = GlobalAlloc(GMEM_MOVEABLE, bytes).map_err(|e| AppError::msg(format!("GlobalAlloc failed: {e}")))?;
                let locked = GlobalLock(hmem);
                if locked.is_null() {
                    return Err(AppError::msg("GlobalLock failed"));
                }
                ptr::copy_nonoverlapping(utf16.as_ptr() as *const u8, locked as *mut u8, bytes);
                let _ = GlobalUnlock(hmem);
                SetClipboardData(CF_UNICODETEXT.0 as u32, HANDLE(hmem.0))
                    .map_err(|e| AppError::msg(format!("SetClipboardData failed: {e}")))?;

                if exclude_history {
                    set_dword_format("ExcludeClipboardContentFromMonitorProcessing", 0)?;
                    set_dword_format("CanIncludeInClipboardHistory", 0)?;
                    set_dword_format("CanUploadToCloudClipboard", 0)?;
                }
                Ok(())
            })();
            let _ = CloseClipboard();
            result
        }
    }

    unsafe fn set_dword_format(name: &str, value: u32) -> AppResult<()> {
        let format_name = wide(name);
        let format = RegisterClipboardFormatW(PCWSTR(format_name.as_ptr()));
        if format == 0 {
            return Ok(());
        }
        let hmem = GlobalAlloc(GMEM_MOVEABLE, 4).map_err(|e| AppError::msg(format!("GlobalAlloc failed: {e}")))?;
        let locked = GlobalLock(hmem);
        if locked.is_null() {
            return Err(AppError::msg("GlobalLock failed"));
        }
        ptr::copy_nonoverlapping(&value as *const u32 as *const u8, locked as *mut u8, 4);
        let _ = GlobalUnlock(hmem);
        let _ = SetClipboardData(format, HANDLE(hmem.0));
        Ok(())
    }

    pub fn history_exclusion_formats_present() -> AppResult<bool> {
        unsafe {
            OpenClipboard(HWND(ptr::null_mut())).map_err(|e| AppError::msg(format!("OpenClipboard failed: {e}")))?;
            let names = [
                "ExcludeClipboardContentFromMonitorProcessing",
                "CanIncludeInClipboardHistory",
                "CanUploadToCloudClipboard",
            ];
            let mut present = true;
            for name in names {
                let format_name = wide(name);
                let format = RegisterClipboardFormatW(PCWSTR(format_name.as_ptr()));
                if format == 0 || GetClipboardData(format).is_err() {
                    present = false;
                    break;
                }
            }
            let _ = CloseClipboard();
            Ok(present)
        }
    }

    pub fn set_non_text() -> AppResult<()> {
        unsafe {
            OpenClipboard(HWND(ptr::null_mut())).map_err(|e| AppError::msg(format!("OpenClipboard failed: {e}")))?;
            let result = EmptyClipboard()
                .map_err(|e| AppError::msg(format!("EmptyClipboard failed: {e}")))
                .and_then(|_| set_dword_format("StrongboxTestNonText", 1));
            let _ = CloseClipboard();
            result
        }
    }

    pub fn hold_open(hold_for: Duration) -> AppResult<()> {
        unsafe {
            OpenClipboard(HWND(ptr::null_mut())).map_err(|e| AppError::msg(format!("OpenClipboard failed: {e}")))?;
            thread::sleep(hold_for);
            let _ = CloseClipboard();
            Ok(())
        }
    }

    pub fn get_text() -> AppResult<String> {
        unsafe {
            OpenClipboard(HWND(ptr::null_mut())).map_err(|e| AppError::msg(format!("OpenClipboard failed: {e}")))?;
            let result = (|| {
                // A picture or an empty clipboard is an answer, not a failure to retry.
                let Ok(handle) = GetClipboardData(CF_UNICODETEXT.0 as u32) else {
                    return Ok(String::new());
                };
                let locked = GlobalLock(windows::Win32::Foundation::HGLOBAL(handle.0));
                if locked.is_null() {
                    return Err(AppError::msg("GlobalLock failed"));
                }
                let mut len = 0usize;
                let ptr16 = locked as *const u16;
                while *ptr16.add(len) != 0 {
                    len += 1;
                    if len > 1_000_000 {
                        break;
                    }
                }
                let slice = std::slice::from_raw_parts(ptr16, len);
                let text = String::from_utf16_lossy(slice);
                let _ = GlobalUnlock(windows::Win32::Foundation::HGLOBAL(handle.0));
                Ok(text)
            })();
            let _ = CloseClipboard();
            result
        }
    }
}

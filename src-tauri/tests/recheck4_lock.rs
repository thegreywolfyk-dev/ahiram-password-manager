//! RECHECK-4 item 4: locking wipes the key at once, even while the clipboard is busy.
//! Made-up data only.
#![cfg(windows)]

use std::thread;
use std::time::{Duration, Instant};

use strongbox_lib::clipboard;
use strongbox_lib::vault::VaultService;

/// One test, because the clipboard is shared by the whole PC.
#[test]
fn lock_does_not_wait_for_the_clipboard() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    vault.create_vault("Violet-Harbor-Cactus-58-TEST").unwrap();

    let secret = "made-up-clipboard-secret-4";
    clipboard::copy_secret(secret, 60).unwrap();
    let holder = thread::spawn(|| clipboard::hold_clipboard_open_for_tests(Duration::from_millis(2500)).unwrap());
    thread::sleep(Duration::from_millis(200));

    let started = Instant::now();
    vault.lock();
    let took = started.elapsed();
    assert!(vault.dek_bytes_for_tests().is_err(), "the key must be gone as soon as lock returns");
    assert!(took < Duration::from_secs(1), "lock waited for the clipboard: {took:?}");

    holder.join().unwrap();
    let deadline = Instant::now() + Duration::from_secs(5);
    while clipboard::read_clipboard_text().unwrap_or_default() == secret {
        assert!(Instant::now() < deadline, "the secret must still be cleared once the clipboard is free");
        thread::sleep(Duration::from_millis(50));
    }

    // Something that is not text has replaced the secret: nothing to clear and nothing to retry.
    clipboard::copy_secret(secret, 60).unwrap();
    clipboard::replace_with_non_text_for_tests().unwrap();
    let started = Instant::now();
    clipboard::clear_copied_secret_if_unchanged().unwrap();
    assert!(started.elapsed() < Duration::from_secs(1), "non-text content must not be retried");
}

//! Finding 18: quitting locks the vault and clears a copied secret, and a busy
//! clipboard is retried until the other program releases it.
//! Made-up secrets only.

use std::thread;
use std::time::Duration;

use std::sync::Arc;

use strongbox_lib::clipboard;
use strongbox_lib::vault::{prepare_for_exit, SharedVault, VaultService};

#[test]
fn finding_18_quit_handler_locks_the_vault() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    assert!(!vault.status().unwrap().locked);

    let shared: Arc<SharedVault> = Arc::new(SharedVault::new(vault));
    prepare_for_exit(&shared);
    assert!(
        shared.lock().status().unwrap().locked,
        "quit/shutdown must lock the vault"
    );
}

#[cfg(windows)]
#[test]
fn finding_18_busy_clipboard_retry_clears_after_release() {
    let secret = "made-up-clipboard-secret-18";
    clipboard::copy_secret(secret, 30).unwrap();
    assert_eq!(clipboard::read_clipboard_text().unwrap(), secret);

    let holder = thread::spawn(|| {
        clipboard::hold_clipboard_open_for_tests(Duration::from_millis(800)).unwrap();
    });
    thread::sleep(Duration::from_millis(100));

    clipboard::clear_copied_secret_if_unchanged()
        .expect("clipboard clear must retry while another program holds the clipboard");
    holder.join().unwrap();

    let current = clipboard::read_clipboard_text().unwrap_or_default();
    assert!(
        current.is_empty(),
        "copied secret must be cleared after the busy clipboard is released"
    );
}

//! Live Windows API probes. These run on a real Windows host.
//! They use only made-up test strings. They do not prove Windows Hello biometrics,
//! sleep, or a locked workstation.

#![cfg(windows)]

use ahiram_lib::clipboard;
use ahiram_lib::dpapi;
use ahiram_lib::osinfo;
use ahiram_lib::session;

#[test]
fn live_windows_os_build_is_reported() {
    let build = osinfo::windows_build();
    assert!(build > 0, "RtlGetVersion should report a Windows build number");
    let caps = osinfo::capabilities();
    assert_eq!(caps.build_number, build);
    println!(
        "LIVE_OS name={} build={} win11={} capture_supported={}",
        caps.os_name, caps.build_number, caps.windows_11_or_newer, caps.capture_exclusion_supported
    );
}

#[test]
fn live_dpapi_protect_unprotect_round_trip() {
    let secret = b"A3-TESTSECRETKEYVALUE0000000001";
    let blob = dpapi::windows_dpapi_protect(secret).expect("CryptProtectData");
    assert!(
        !blob.windows(secret.len()).any(|w| w == secret),
        "DPAPI blob must not contain the plaintext Secret Key"
    );
    let plain = dpapi::windows_dpapi_unprotect(&blob).expect("CryptUnprotectData");
    assert_eq!(plain, secret);
    println!("LIVE_DPAPI protect_bytes={} unprotect_ok=true", blob.len());
}

/// Asks the real Windows. A build machine has no Hello, so this only proves that asking works and that a no has a reason.
#[test]
fn windows_hello_check_answers() {
    let answer = ahiram_lib::hello::check_pc(ahiram_lib::hello::Way::Hello);
    println!("LIVE_HELLO ready={}", answer.is_ok());
    if let Err(err) = answer {
        assert!(!err.to_string().is_empty());
    }
}

#[test]
fn live_clipboard_copy_and_hash_clear() {
    let secret = "made-up-clipboard-secret-42";
    clipboard::copy_secret(secret, 30).expect("copy made-up secret");
    let current = clipboard::read_clipboard_text().expect("read clipboard");
    assert_eq!(current, secret);
    let excluded = clipboard::clipboard_history_exclusion_formats_present().expect("history formats");
    assert!(excluded, "copied secrets must set Windows Clipboard History exclusion formats");
    clipboard::clear_copied_secret_if_unchanged().expect("clear if unchanged");
    let after = clipboard::read_clipboard_text().unwrap_or_default();
    assert_ne!(after, secret, "clipboard should clear the copied secret when unchanged");
    println!("LIVE_CLIPBOARD copied_and_cleared=true");
}

#[test]
fn live_workstation_lock_probe_does_not_lock_the_pc() {
    let locked = session::workstation_locked();
    println!("LIVE_WORKSTATION_LOCKED_NOW={locked}");
    // This VM session is expected to be unlocked. Sleep/lock auto-lock is not triggered here.
}

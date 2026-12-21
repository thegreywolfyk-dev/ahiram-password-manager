//! Live Windows API probes. These run on a real Windows host.
//! They use only made-up test strings. They do not prove Windows Hello biometrics,
//! sleep, or a locked workstation.

#![cfg(windows)]

use strongbox_lib::clipboard;
use strongbox_lib::hello;
use strongbox_lib::osinfo;
use strongbox_lib::session;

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
    let blob = hello::windows_dpapi_protect(secret).expect("CryptProtectData");
    assert!(
        !blob.windows(secret.len()).any(|w| w == secret),
        "DPAPI blob must not contain the plaintext Secret Key"
    );
    let plain = hello::windows_dpapi_unprotect(&blob).expect("CryptUnprotectData");
    assert_eq!(plain, secret);
    println!("LIVE_DPAPI protect_bytes={} unprotect_ok=true", blob.len());
}

#[test]
fn live_windows_hello_availability_probe() {
    let available = hello::hello_available();
    println!("LIVE_HELLO available={available}");
    // Availability may be false on a headless VM with no biometric hardware.
    // This probe only records the live Windows result.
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

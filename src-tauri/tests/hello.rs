//! Windows Hello: the vault's side of it. What Windows signs is made up here, because a test has no face.
use std::fs;
use std::path::Path;

use ahiram_lib::backup::RestoreSwapInterrupt;
use ahiram_lib::hello::{self, Way};
use ahiram_lib::vault::VaultService;
use sha2::{Digest, Sha256};

const PW: &str = "Copper-Meadow-Lantern-91-TEST";
const PW2: &str = "Marble-Tundra-Whistle-73-TEST";
const DAY: i64 = 86_400;

/// Stands in for the security chip: always the same answer to the same question.
fn sign(challenge: &[u8]) -> Vec<u8> {
    (0u8..8).flat_map(|n| Sha256::digest([b"made-up chip", challenge, &[n]].concat()).to_vec()).collect()
}

fn vault_with_hello(dir: &Path) -> (VaultService, String) {
    let mut vault = VaultService::for_tests(dir.to_path_buf());
    let key = vault.create_vault(PW).unwrap().secret_key;
    turn_on(&mut vault, PW);
    (vault, key)
}

fn turn_on(vault: &mut VaultService, password: &str) {
    let ticket = vault.begin_hello_setup(Way::Hello, password).unwrap();
    vault.finish_hello_setup(&ticket, &sign(&ticket.challenge)).unwrap();
}

fn unlock(vault: &mut VaultService) -> Result<(), String> {
    let ticket = vault.begin_hello_unlock(Way::Hello).map_err(|e| e.to_string())?;
    vault.finish_hello_unlock(&ticket, &sign(&ticket.challenge)).map_err(|e| e.to_string())
}

fn open(vault: &VaultService) -> bool {
    !vault.status().unwrap().locked
}

#[test]
fn hello_opens_the_vault_also_after_a_restart_and_the_password_still_works() {
    let dir = tempfile::tempdir().unwrap();
    let (mut vault, _) = vault_with_hello(dir.path());
    vault.lock();
    unlock(&mut vault).unwrap();
    assert!(open(&vault));
    drop(vault);

    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    assert!(vault.status().unwrap().hello_enabled);
    unlock(&mut vault).unwrap();
    vault.lock();
    vault.unlock(PW, None).unwrap();
}

#[test]
fn hello_is_off_until_turned_on_with_the_master_password() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    vault.create_vault(PW).unwrap();
    assert!(!vault.status().unwrap().hello_enabled);
    assert!(vault.begin_hello_setup(Way::Hello, "Wrong-Password-TEST").is_err());
    assert!(!dir.path().join("hello.key").exists());
    vault.lock();
    assert!(vault.begin_hello_setup(Way::Hello, PW).is_err(), "only from an open vault");
    assert!(unlock(&mut vault).is_err());
}

#[test]
fn another_signature_or_a_changed_file_opens_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let (mut vault, _) = vault_with_hello(dir.path());
    vault.lock();
    let ticket = vault.begin_hello_unlock(Way::Hello).unwrap();
    let mut wrong = sign(&ticket.challenge);
    wrong[0] ^= 1;
    for signature in [wrong, vec![0; 256], vec![], ticket.challenge.clone()] {
        assert!(vault.finish_hello_unlock(&ticket, &signature).is_err());
        assert!(!open(&vault));
    }
    let path = dir.path().join("hello.key");
    fs::write(&path, b"changed").unwrap();
    assert!(unlock(&mut vault).unwrap_err().contains("Master Password"));
    vault.unlock(PW, None).unwrap();
}

/// The difference with a plain yes or no: someone who can read everything this Windows user can, still has no key.
#[test]
fn the_file_alone_does_not_give_the_vault_key() {
    let dir = tempfile::tempdir().unwrap();
    let (vault, key) = vault_with_hello(dir.path());
    let blob = fs::read(dir.path().join("hello.key")).unwrap();
    #[cfg(windows)]
    let plain = ahiram_lib::dpapi::windows_dpapi_unprotect(&blob).unwrap();
    #[cfg(not(windows))]
    let plain = blob;
    let text = String::from_utf8(plain).unwrap();
    assert!(text.contains("challenge_hex"), "the test must see the real content");
    let dek = vault.dek_bytes_for_tests().unwrap();
    assert!(!text.contains(&hex::encode(dek)));
    assert!(!text.contains(&key) && !text.contains(PW));
}

#[test]
fn a_new_master_password_turns_hello_off() {
    for rotate in [false, true] {
        let dir = tempfile::tempdir().unwrap();
        let (mut vault, _) = vault_with_hello(dir.path());
        vault.change_master_password_and_rotate_key(PW, PW2, None, rotate).unwrap();
        assert!(!vault.status().unwrap().hello_enabled, "rotate {rotate}");
        vault.lock();
        assert!(unlock(&mut vault).is_err());
        vault.unlock(PW2, None).unwrap();
        turn_on(&mut vault, PW2);
        vault.lock();
        unlock(&mut vault).unwrap();
    }
}

#[test]
fn an_old_hello_file_cannot_open_a_vault_with_a_new_key() {
    let dir = tempfile::tempdir().unwrap();
    let (mut vault, _) = vault_with_hello(dir.path());
    let old = fs::read(dir.path().join("hello.key")).unwrap();
    vault.change_master_password_and_rotate_key(PW, PW2, None, true).unwrap();
    vault.lock();
    fs::write(dir.path().join("hello.key"), old).unwrap();
    assert!(unlock(&mut vault).is_err());
    assert!(!open(&vault));
}

#[test]
fn turning_it_off_and_restoring_a_backup_remove_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let (mut vault, key) = vault_with_hello(dir.path());
    vault.turn_off_hello(Way::Hello).unwrap();
    assert!(!dir.path().join("hello.key").exists());

    turn_on(&mut vault, PW);
    let backup = vault.create_backup(None).unwrap();
    vault.restore_from_backup_with_interrupt(Path::new(&backup.path), PW, &key, RestoreSwapInterrupt::None).unwrap();
    assert!(!dir.path().join("hello.key").exists());
}

#[test]
fn backups_never_contain_the_hello_file() {
    let dir = tempfile::tempdir().unwrap();
    let other = tempfile::tempdir().unwrap();
    let (mut vault, _) = vault_with_hello(dir.path());
    vault.create_backup(Some(other.path())).unwrap();
    for entry in fs::read_dir(other.path()).unwrap() {
        assert!(!entry.unwrap().file_name().to_string_lossy().contains("hello"));
    }
}

#[test]
fn the_master_password_is_needed_every_two_weeks() {
    let dir = tempfile::tempdir().unwrap();
    let (mut vault, _) = vault_with_hello(dir.path());
    vault.lock();
    let now = ahiram_lib::vault::now_secs();
    vault.set_now_for_tests(now + 13 * DAY);
    unlock(&mut vault).unwrap();
    vault.lock();
    vault.set_now_for_tests(now + 15 * DAY);
    assert!(vault.status().unwrap().hello_requires_master_password, "using Hello must not reset the count");
    assert!(unlock(&mut vault).unwrap_err().contains("Master Password"));
    vault.set_now_for_tests(now - DAY);
    assert!(unlock(&mut vault).is_err(), "a clock turned back must not help");
    vault.set_now_for_tests(now + 15 * DAY);
    vault.unlock(PW, None).unwrap();
}

/// The PC goes to sleep or is locked while Windows is still asking.
#[test]
fn an_answer_from_before_a_lock_does_not_count() {
    let dir = tempfile::tempdir().unwrap();
    let (mut vault, _) = vault_with_hello(dir.path());
    vault.lock();
    let ticket = vault.begin_hello_unlock(Way::Hello).unwrap();
    vault.lock();
    assert!(vault.finish_hello_unlock(&ticket, &sign(&ticket.challenge)).is_err());
    assert!(!open(&vault));

    vault.unlock(PW, None).unwrap();
    vault.turn_off_hello(Way::Hello).unwrap();
    let ticket = vault.begin_hello_setup(Way::Hello, PW).unwrap();
    vault.lock();
    vault.unlock(PW, None).unwrap();
    assert!(vault.finish_hello_setup(&ticket, &sign(&ticket.challenge)).is_err());
    assert!(!dir.path().join("hello.key").exists());
}

#[test]
fn every_vault_folder_has_its_own_key_in_windows() {
    let (a, b) = (hello::key_name(Path::new("C:\\A"), Way::Hello), hello::key_name(Path::new("C:\\B"), Way::Hello));
    assert_ne!(a, b);
    assert_ne!(a, hello::key_name(Path::new("C:\\A"), Way::Stick));
    assert!(a.starts_with("Ahiram-") && !a.contains('\\'));
}

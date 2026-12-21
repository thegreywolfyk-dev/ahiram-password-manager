//! RECHECK-4 items 1 and 6: a vault key change that stops partway must never lose the vault.
//! A "crash" leaves every file exactly as a power cut would. Made-up data only.

use std::fs;
use std::path::Path;

use strongbox_lib::models::{Category, ItemPayload, VaultItem};
use strongbox_lib::vault::{RotationInterrupt, VaultService};

const OLD: &str = "Violet-Harbor-Cactus-58-TEST";
const NEW: &str = "Copper-Meadow-Lantern-91-TEST";

fn new_vault(dir: &Path) -> VaultService {
    let mut vault = VaultService::for_tests(dir.to_path_buf());
    vault.create_vault(OLD).unwrap();
    vault
        .save_item(VaultItem {
            id: String::new(),
            category: Category::Login,
            favorite: false,
            created_at: 0,
            updated_at: 0,
            unreadable: false,
            payload: ItemPayload {
                title: "Rekey Login".into(),
                username: "rekey-user".into(),
                password: "Made-up-Rekey-Password-4!".into(),
                ..Default::default()
            },
        })
        .unwrap();
    vault
}

fn assert_item_readable(vault: &VaultService) {
    let items = vault.list_items(Some("rekey-user"), None, None, false).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(vault.get_item(&items[0].id).unwrap().payload.password, "Made-up-Rekey-Password-4!");
}

fn assert_no_leftovers(dir: &Path) {
    for name in ["vault.rekey.db", "vault.header.next", "rekey-in-progress.json"] {
        assert!(!dir.join(name).exists(), "{name} must be cleaned up");
    }
}

#[test]
fn power_cut_at_every_step_leaves_a_vault_that_opens() {
    for (crash, expected, refused) in [
        (RotationInterrupt::CrashAfterRekeyStaged, OLD, NEW),
        (RotationInterrupt::CrashAfterRekeyMarker, OLD, NEW),
        (RotationInterrupt::CrashAfterRekeyDbReplaced, NEW, OLD),
        (RotationInterrupt::CrashAfterRekeyHeaderReplaced, NEW, OLD),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let mut vault = new_vault(dir.path());
        vault.rotate_key_with_interrupt_for_tests(OLD, NEW, crash).unwrap_err();
        drop(vault);

        let mut restarted = VaultService::for_tests(dir.path().to_path_buf());
        assert!(restarted.status().unwrap().initialized, "{crash:?}: the vault must still be found");
        assert!(restarted.unlock(refused, None).is_err(), "{crash:?}");
        restarted.unlock(expected, None).unwrap_or_else(|e| panic!("{crash:?}: vault did not open: {e}"));
        assert_item_readable(&restarted);
        assert_no_leftovers(dir.path());
    }
}

#[test]
fn error_at_every_step_leaves_the_app_open_and_working() {
    for (fail, expected) in [
        (RotationInterrupt::FailAfterRekeyStaged, OLD),
        (RotationInterrupt::FailAfterRekeyMarker, OLD),
        (RotationInterrupt::FailAfterRekeyDbReplaced, NEW),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let mut vault = new_vault(dir.path());
        let result = vault.rotate_key_with_interrupt_for_tests(OLD, NEW, fail);
        assert_eq!(result.is_ok(), expected == NEW, "{fail:?}: the reported result must match the password in force");
        assert!(!vault.status().unwrap().locked, "{fail:?}");
        assert_item_readable(&vault);
        assert_no_leftovers(dir.path());

        vault.lock();
        vault.unlock(expected, None).unwrap();
        assert_item_readable(&vault);
    }
}

#[test]
fn unrecognized_vault_file_keeps_the_only_copy_of_the_new_key() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = new_vault(dir.path());
    vault
        .rotate_key_with_interrupt_for_tests(OLD, NEW, RotationInterrupt::CrashAfterRekeyDbReplaced)
        .unwrap_err();
    drop(vault);
    let db = dir.path().join("vault.db");
    let good = fs::read(&db).unwrap();
    fs::write(&db, b"damaged by something else").unwrap();

    let mut restarted = VaultService::for_tests(dir.path().to_path_buf());
    let status = restarted.status().expect("the unlock screen, with its Restore button, must still appear");
    assert!(status.initialized);
    assert!(status.restore_recovery_notice.unwrap().contains("Nothing was deleted"));
    assert!(dir.path().join("vault.header.next").exists(), "the new key must not be deleted");

    fs::write(&db, good).unwrap();
    restarted.unlock(NEW, None).expect("putting the right file back must be enough");
    assert_item_readable(&restarted);
}

#[test]
fn a_backup_can_be_restored_over_an_unfinished_key_change() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    let secret_key = vault.create_vault(OLD).unwrap().secret_key;
    drop(vault);
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    vault.unlock(OLD, None).unwrap();
    let backup = vault.create_backup(None).unwrap();
    vault
        .rotate_key_with_interrupt_for_tests(OLD, NEW, RotationInterrupt::CrashAfterRekeyDbReplaced)
        .unwrap_err();
    drop(vault);
    fs::write(dir.path().join("vault.db"), b"damaged by something else").unwrap();

    let mut restarted = VaultService::for_tests(dir.path().to_path_buf());
    restarted.restore_from_backup(Path::new(&backup.path), OLD, &secret_key).unwrap();
    assert_no_leftovers(dir.path());
    restarted.lock();
    restarted.unlock(OLD, None).unwrap();
}

#[test]
fn a_journal_left_by_an_earlier_attempt_does_not_spoil_the_next_one() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = new_vault(dir.path());
    fs::write(dir.path().join("vault.rekey.db"), b"half-written copy").unwrap();
    fs::write(dir.path().join("vault.rekey.db-journal"), b"journal of the half-written copy").unwrap();

    vault.rotate_key_with_interrupt_for_tests(OLD, NEW, RotationInterrupt::None).unwrap();
    assert_item_readable(&vault);
    assert!(!dir.path().join("vault.rekey.db-journal").exists());
    vault.lock();
    vault.unlock(NEW, None).unwrap();
}

//! RECHECK-3 and RECHECK-4 items 2 and 3: moving the vault out of the program folder must
//! never lose it or lose sight of it. A "crash" leaves files as a power cut would.
//! Made-up passwords and item data only.

use std::fs;
use std::path::Path;

use strongbox_lib::migrate::{migrate_legacy_vault, migrate_legacy_vault_with_interrupt, MoveInterrupt};
use strongbox_lib::models::{Category, ItemPayload, VaultItem};
use strongbox_lib::paths::{backups_dir, resolve_data_dir, secret_key_path, vault_db_path, vault_header_path};
use strongbox_lib::vault::VaultService;

const PASSWORD: &str = "Violet-Harbor-Cactus-58-TEST";

fn seed_legacy(dir: &Path) {
    fs::create_dir_all(dir).unwrap();
    fs::write(dir.join("strongbox.exe"), b"program-binary").unwrap();
    let mut vault = VaultService::for_tests(dir.to_path_buf());
    vault.create_vault(PASSWORD).unwrap();
    vault
        .save_item(VaultItem {
            id: String::new(),
            category: Category::Login,
            favorite: false,
            created_at: 0,
            updated_at: 0,
            unreadable: false,
            payload: ItemPayload {
                title: "Migrated Login".into(),
                username: "migrate-user".into(),
                password: "Made-up-Migrate-Password-R3!".into(),
                ..Default::default()
            },
        })
        .unwrap();
    vault.create_backup(None).unwrap();
    vault.lock();
    let safety = dir.join("replaced-vault-1700000000");
    fs::create_dir_all(&safety).unwrap();
    fs::write(safety.join("vault.db"), b"made-up older copy").unwrap();
}

fn assert_opens(dir: &Path) {
    let mut vault = VaultService::for_tests(dir.to_path_buf());
    assert!(vault.status().unwrap().initialized, "the vault must be found");
    vault.unlock(PASSWORD, None).expect("the vault must open with the saved Secret Key");
    let items = vault.list_items(Some("migrate-user"), None, None, false).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(vault.get_item(&items[0].id).unwrap().payload.password, "Made-up-Migrate-Password-R3!");
}

#[test]
fn recheck3_successful_migration_moves_vault_backups_and_safety_copies() {
    let root = tempfile::tempdir().unwrap();
    let legacy = root.path().join("Strongbox");
    let next = root.path().join("StrongboxData");
    seed_legacy(&legacy);

    assert!(migrate_legacy_vault(&next, &legacy).unwrap());
    assert!(secret_key_path(&next).exists());
    assert!(backups_dir(&next).exists());
    assert!(next.join("replaced-vault-1700000000").join("vault.db").exists());
    let left: Vec<_> = fs::read_dir(&legacy).unwrap().map(|e| e.unwrap().file_name()).collect();
    assert_eq!(left, ["strongbox.exe"], "only the program stays in the old folder");
    assert_opens(&next);
    assert!(!migrate_legacy_vault(&next, &legacy).unwrap(), "a second start has nothing to move");
}

#[test]
fn power_cut_at_every_step_still_ends_with_the_vault_in_the_new_folder() {
    for crash in [MoveInterrupt::CrashDuringCopy, MoveInterrupt::CrashBeforeRename, MoveInterrupt::CrashAfterRename] {
        let root = tempfile::tempdir().unwrap();
        let legacy = root.path().join("Strongbox");
        let next = root.path().join("StrongboxData");
        seed_legacy(&legacy);
        migrate_legacy_vault_with_interrupt(&next, &legacy, crash).unwrap_err();

        let (dir, notice) = resolve_data_dir(root.path()).unwrap();
        assert_eq!(dir, next, "{crash:?}");
        assert_eq!(notice, None, "{crash:?}");
        assert_opens(&dir);
        assert!(!vault_db_path(&legacy).exists(), "{crash:?}: the old copy must be cleaned up");
        assert!(!root.path().join("StrongboxData.moving").exists(), "{crash:?}");
    }
}

#[test]
fn failed_copy_keeps_using_the_old_folder_and_says_so() {
    let root = tempfile::tempdir().unwrap();
    let legacy = root.path().join("Strongbox");
    seed_legacy(&legacy);
    // A file where the temporary folder belongs makes the copy impossible.
    fs::write(root.path().join("StrongboxData.moving"), b"in the way").unwrap();

    let (dir, notice) = resolve_data_dir(root.path()).unwrap();
    assert_eq!(dir, legacy);
    assert!(notice.unwrap().contains("could not be moved"));
    assert_opens(&dir);
}

/// Hold a file open so that Windows refuses to delete it, as a virus scanner might.
#[cfg(windows)]
#[test]
fn locked_old_file_never_sends_the_app_back_to_the_old_folder() {
    use std::os::windows::fs::OpenOptionsExt;
    let root = tempfile::tempdir().unwrap();
    let legacy = root.path().join("Strongbox");
    let next = root.path().join("StrongboxData");
    seed_legacy(&legacy);
    let held = fs::OpenOptions::new()
        .read(true)
        .share_mode(1) // others may read, not delete
        .open(vault_header_path(&legacy))
        .unwrap();

    let (dir, notice) = resolve_data_dir(root.path()).unwrap();
    assert_eq!(dir, next);
    assert!(notice.unwrap().contains("could not be deleted"));
    assert_opens(&dir);

    drop(held);
    let (dir, notice) = resolve_data_dir(root.path()).unwrap();
    assert_eq!((dir, notice), (next, None));
    assert!(!vault_header_path(&legacy).exists(), "the next start must finish the clean-up");
}

#[test]
fn a_different_vault_in_the_old_folder_is_never_deleted() {
    let root = tempfile::tempdir().unwrap();
    let legacy = root.path().join("Strongbox");
    let next = root.path().join("StrongboxData");
    seed_legacy(&legacy);
    migrate_legacy_vault_with_interrupt(&next, &legacy, MoveInterrupt::CrashAfterRename).unwrap_err();
    fs::write(vault_db_path(&legacy), b"another vault made since then").unwrap();

    let (dir, _) = resolve_data_dir(root.path()).unwrap();
    assert_eq!(dir, next);
    assert_eq!(fs::read(vault_db_path(&legacy)).unwrap(), b"another vault made since then");
}

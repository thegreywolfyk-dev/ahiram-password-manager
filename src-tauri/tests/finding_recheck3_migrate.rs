//! RECHECK-3: move the vault out of the program folder and migrate safely.
//! Made-up passwords and item data only.

use std::fs;

use strongbox_lib::migrate::{migrate_legacy_vault, migrate_legacy_vault_failing_after_copy_for_tests};
use strongbox_lib::models::{Category, ItemPayload, VaultItem};
use strongbox_lib::paths::{backups_dir, secret_key_path, vault_db_path, vault_header_path};
use strongbox_lib::vault::VaultService;

fn item() -> VaultItem {
    VaultItem {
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
            url: "https://migrate.example/login".into(),
            notes: "made-up migrate note".into(),
            ..Default::default()
        },
    }
}

fn seed_legacy(dir: &std::path::Path) -> String {
    let mut vault = VaultService::for_tests(dir.to_path_buf());
    let created = vault.create_vault("MasterPassword-TEST").unwrap();
    vault.save_item(item()).unwrap();
    vault.create_backup(None).unwrap();
    vault.lock();
    created.secret_key
}

#[test]
fn recheck3_successful_migration_moves_vault_and_backups() {
    let root = tempfile::tempdir().unwrap();
    let legacy = root.path().join("Strongbox");
    let next = root.path().join("StrongboxData");
    fs::create_dir_all(&legacy).unwrap();
    fs::write(legacy.join("strongbox.exe"), b"program-binary").unwrap();
    let secret = seed_legacy(&legacy);
    assert!(vault_db_path(&legacy).exists());
    assert!(backups_dir(&legacy).exists());

    let migrated = migrate_legacy_vault(&next, &legacy).unwrap();
    assert!(migrated);
    assert!(vault_db_path(&next).exists());
    assert!(vault_header_path(&next).exists());
    assert!(secret_key_path(&next).exists());
    assert!(backups_dir(&next).exists());
    assert!(!vault_db_path(&legacy).exists());
    assert!(!vault_header_path(&legacy).exists());
    assert!(legacy.join("strongbox.exe").exists(), "program binaries must stay in the old folder");

    let mut vault = VaultService::for_tests(next);
    vault
        .unlock("MasterPassword-TEST", Some(&secret))
        .expect("migrated vault must open");
    let items = vault.list_items(Some("migrate-user"), None, None, false).unwrap();
    assert_eq!(items.len(), 1);
    let opened = vault.get_item(&items[0].id).unwrap();
    assert_eq!(opened.payload.password, "Made-up-Migrate-Password-R3!");
}

#[test]
fn recheck3_failed_migration_leaves_legacy_vault_intact() {
    let root = tempfile::tempdir().unwrap();
    let legacy = root.path().join("Strongbox");
    let next = root.path().join("StrongboxData");
    fs::create_dir_all(&legacy).unwrap();
    let secret = seed_legacy(&legacy);
    let original_db = fs::read(vault_db_path(&legacy)).unwrap();
    let original_header = fs::read(vault_header_path(&legacy)).unwrap();
    let backup_count = fs::read_dir(backups_dir(&legacy)).unwrap().count();

    let err = migrate_legacy_vault_failing_after_copy_for_tests(&next, &legacy)
        .expect_err("partial migration must fail");
    assert!(err.to_string().contains("simulated migration failure"));

    assert_eq!(fs::read(vault_db_path(&legacy)).unwrap(), original_db);
    assert_eq!(fs::read(vault_header_path(&legacy)).unwrap(), original_header);
    assert_eq!(fs::read_dir(backups_dir(&legacy)).unwrap().count(), backup_count);
    assert!(!vault_db_path(&next).exists());

    let mut vault = VaultService::for_tests(legacy);
    vault
        .unlock("MasterPassword-TEST", Some(&secret))
        .expect("legacy vault must still open after a failed migration");
    let items = vault.list_items(Some("migrate-user"), None, None, false).unwrap();
    assert_eq!(items.len(), 1);
}

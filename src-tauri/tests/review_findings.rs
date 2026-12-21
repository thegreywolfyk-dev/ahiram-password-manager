//! Regression tests for the independent review of commit 1d1e743.
//! Each test is written against behaviour that was missing on that commit.
//! Made-up passwords and item data only.

use std::fs;
use std::path::{Path, PathBuf};

use strongbox_lib::models::{Category, ItemPayload, VaultItem};
use strongbox_lib::paths::{secret_key_path, vault_db_path};
use strongbox_lib::vault::VaultService;

fn sample_item(title: &str, username: &str, password: &str, notes: &str) -> VaultItem {
    VaultItem {
        id: String::new(),
        category: Category::Login,
        favorite: false,
        created_at: 0,
        updated_at: 0,
        payload: ItemPayload {
            title: title.into(),
            username: username.into(),
            password: password.into(),
            url: "https://restore.example/login".into(),
            notes: notes.into(),
            totp: "otpauth://totp/Restore:user?secret=JBSWY3DPEHPK3PXP".into(),
            ..Default::default()
        },
    }
}

fn repo_file(relative: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("..").join(relative);
    fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

fn make_backup() -> (tempfile::TempDir, String, PathBuf) {
    let source = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(source.path().to_path_buf());
    let created = vault.create_vault("MasterPassword-TEST").unwrap();
    vault
        .save_item(sample_item(
            "New PC Login",
            "new-pc-user",
            "Made-up-Restore-Password-11!",
            "made-up restore note",
        ))
        .unwrap();
    let backup = vault.create_backup(None).unwrap();
    vault.lock();
    (source, created.secret_key, PathBuf::from(backup.path))
}

/// Finding 1: a new PC can restore through the same flow the first-run screen uses,
/// the Secret Key is saved with DPAPI, and later unlocks do not need the Emergency Kit.
/// The unlock screen must also offer a different Secret Key when a saved key is present.
#[test]
fn finding_1_new_pc_restore_saves_dpapi_secret_key_and_unlocks_cleanly() {
    let app = repo_file("src/App.tsx");
    assert!(
        app.contains("Restore from backup"),
        "first-run screen must offer Restore from backup"
    );
    assert!(
        app.contains("Use a different Secret Key"),
        "unlock screen must offer Use a different Secret Key"
    );
    let api = repo_file("src/api.ts");
    assert!(
        api.contains("restore_from_backup") || api.contains("restoreFromBackup"),
        "the restore screen must call a restore command that takes Secret Key and Master Password"
    );

    let (_source, secret_key, backup_path) = make_backup();
    let fresh = tempfile::tempdir().unwrap();
    let mut restored = VaultService::for_tests(fresh.path().to_path_buf());
    assert!(!restored.status().unwrap().initialized);

    restored
        .restore_from_backup(&backup_path, "MasterPassword-TEST", &secret_key)
        .expect("restore with Secret Key and Master Password");
    assert!(
        secret_key_path(fresh.path()).exists(),
        "successful restore must save the Secret Key with DPAPI"
    );
    assert!(!restored.status().unwrap().locked);
    let items = restored.list_items(Some("new-pc-user"), None, None, false).unwrap();
    assert_eq!(items.len(), 1);

    restored.lock();
    restored
        .unlock("MasterPassword-TEST", None)
        .expect("after restore, unlock must work from the saved DPAPI Secret Key");
    let item = restored.get_item(&items[0].id).unwrap();
    assert_eq!(item.payload.password, "Made-up-Restore-Password-11!");

    // Same persistence requirement using the older restore + unlock commands, so this
    // assertion can be re-run against commit 1d1e743.
    let older = tempfile::tempdir().unwrap();
    let mut older_vault = VaultService::for_tests(older.path().to_path_buf());
    older_vault.restore_backup(&backup_path).unwrap();
    older_vault
        .unlock("MasterPassword-TEST", Some(&secret_key))
        .unwrap();
    older_vault.lock();
    assert!(
        secret_key_path(older.path()).exists(),
        "unlocking with a typed Secret Key must save it with DPAPI"
    );
    older_vault
        .unlock("MasterPassword-TEST", None)
        .expect("saved Secret Key must unlock without retyping the Emergency Kit");

    // A leftover dummy key on disk must not trap the user: unlock with a different Secret Key.
    restored.lock();
    fs::write(secret_key_path(fresh.path()), b"not-the-real-dpapi-blob").ok();
    // Recreate a valid DPAPI blob for a different made-up key by writing through store after a dummy vault...
    // Instead, simulate the dummy-key trap: save a different vault's DPAPI key, then unlock with the real key.
    let dummy_dir = tempfile::tempdir().unwrap();
    let mut dummy = VaultService::for_tests(dummy_dir.path().to_path_buf());
    dummy.create_vault("DummyMasterPassword-TEST").unwrap();
    dummy.lock();
    fs::copy(secret_key_path(dummy_dir.path()), secret_key_path(fresh.path())).unwrap();

    let mut trapped = VaultService::for_tests(fresh.path().to_path_buf());
    assert!(
        trapped.unlock("MasterPassword-TEST", None).is_err(),
        "the dummy saved Secret Key must not open the restored vault"
    );
    trapped
        .unlock("MasterPassword-TEST", Some(&secret_key))
        .expect("Use a different Secret Key must unlock with the Emergency Kit key");
    trapped.lock();
    trapped
        .unlock("MasterPassword-TEST", None)
        .expect("after using a different Secret Key, the correct key must be saved");
    assert!(vault_db_path(fresh.path()).exists());
}

fn live_vault_with_item() -> (tempfile::TempDir, String, String) {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    let created = vault.create_vault("MasterPassword-TEST").unwrap();
    vault
        .save_item(sample_item(
            "Live Vault Item",
            "live-user",
            "Made-up-Live-Password-22!",
            "live note",
        ))
        .unwrap();
    vault.lock();
    (dir, created.secret_key, "Live Vault Item".into())
}

fn assert_live_vault_intact(dir: &Path, secret_key: &str) {
    assert!(vault_db_path(dir).exists(), "live vault.db must still exist");
    assert!(dir.join("vault.header").exists(), "live vault.header must still exist");
    let mut vault = VaultService::for_tests(dir.to_path_buf());
    vault
        .unlock("MasterPassword-TEST", Some(secret_key))
        .expect("live vault must still unlock after a failed restore");
    let items = vault.list_items(Some("live-user"), None, None, false).unwrap();
    assert_eq!(items.len(), 1);
    let item = vault.get_item(&items[0].id).unwrap();
    assert_eq!(item.payload.password, "Made-up-Live-Password-22!");
}

/// Finding 2: a bad backup must not delete the live vault. A valid restore keeps a dated safety copy.
#[test]
fn finding_2_bad_restore_leaves_live_vault_intact_and_valid_restore_keeps_safety_copy() {
    let app = repo_file("src/App.tsx");
    assert!(
        app.contains("dated safety copy") && app.contains("window.confirm"),
        "restore must ask for confirmation and mention the safety copy"
    );

    let (live, live_key, _) = live_vault_with_item();
    let (_source, backup_key, backup_path) = make_backup();

    // Missing header
    let missing_header_dir = tempfile::tempdir().unwrap();
    let orphan_db = missing_header_dir.path().join("orphan-backup.db");
    fs::copy(&backup_path, &orphan_db).unwrap();
    let mut vault = VaultService::for_tests(live.path().to_path_buf());
    let err = vault.restore_from_backup(&orphan_db, "MasterPassword-TEST", &backup_key);
    assert!(err.is_err(), "restore must fail when the .header is missing");
    assert_live_vault_intact(live.path(), &live_key);

    // Corrupt database
    let corrupt_dir = tempfile::tempdir().unwrap();
    let corrupt_db = corrupt_dir.path().join("strongbox-backup-corrupt.db");
    let corrupt_header = corrupt_dir.path().join("strongbox-backup-corrupt.header");
    fs::copy(&backup_path, &corrupt_db).unwrap();
    fs::copy(backup_path.with_extension("header"), &corrupt_header).unwrap();
    let mut bytes = fs::read(&corrupt_db).unwrap();
    for b in bytes.iter_mut().take(64) {
        *b ^= 0xff;
    }
    fs::write(&corrupt_db, bytes).unwrap();
    let mut vault = VaultService::for_tests(live.path().to_path_buf());
    let err = vault.restore_from_backup(&corrupt_db, "MasterPassword-TEST", &backup_key);
    assert!(err.is_err(), "restore must fail when the backup database is corrupt");
    assert_live_vault_intact(live.path(), &live_key);

    // Wrong password
    let mut vault = VaultService::for_tests(live.path().to_path_buf());
    let err = vault.restore_from_backup(&backup_path, "Wrong-Password-TEST", &backup_key);
    assert!(err.is_err(), "restore must fail when the Master Password is wrong");
    assert_live_vault_intact(live.path(), &live_key);

    // Valid restore replaces the vault and keeps a dated safety copy of the previous one.
    let mut vault = VaultService::for_tests(live.path().to_path_buf());
    vault
        .restore_from_backup(&backup_path, "MasterPassword-TEST", &backup_key)
        .expect("valid restore");
    let items = vault.list_items(Some("new-pc-user"), None, None, false).unwrap();
    assert_eq!(items.len(), 1);
    vault.lock();

    let safety: Vec<_> = fs::read_dir(live.path())
        .unwrap()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|s| s.to_str())
                .map(|n| n.starts_with("replaced-vault-"))
                .unwrap_or(false)
        })
        .collect();
    assert_eq!(safety.len(), 1, "valid restore must keep one dated safety copy");
    assert!(safety[0].join("vault.db").exists());
    assert!(safety[0].join("vault.header").exists());

    let mut old = VaultService::for_tests(safety[0].clone());
    old.unlock("MasterPassword-TEST", Some(&live_key))
        .expect("safety copy must still open with the replaced vault's credentials");
    let old_items = old.list_items(Some("live-user"), None, None, false).unwrap();
    assert_eq!(old_items.len(), 1);
}

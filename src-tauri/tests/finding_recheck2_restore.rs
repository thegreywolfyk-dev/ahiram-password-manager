//! RECHECK-2 item 6: a power cut between replacing vault.db and vault.header
//! must roll back from the safety copy on the next startup.
//! Made-up passwords and item data only.

use std::path::Path;

use strongbox_lib::backup::RestoreSwapInterrupt;
use strongbox_lib::models::{Category, ItemPayload, VaultItem};
use strongbox_lib::vault::VaultService;

fn item(title: &str, username: &str, password: &str) -> VaultItem {
    VaultItem {
        id: String::new(),
        category: Category::Login,
        favorite: false,
        created_at: 0,
        updated_at: 0,
        unreadable: false,
        payload: ItemPayload {
            title: title.into(),
            username: username.into(),
            password: password.into(),
            url: "https://powercut.example/login".into(),
            notes: "made-up power-cut note".into(),
            ..Default::default()
        },
    }
}

#[test]
fn recheck2_power_cut_during_restore_rolls_back_on_startup() {
    let source = tempfile::tempdir().unwrap();
    let mut source_vault = VaultService::for_tests(source.path().to_path_buf());
    let backup_created = source_vault.create_vault("MasterPassword-BACKUP").unwrap();
    source_vault
        .save_item(item("Backup Login", "backup-user", "Made-up-Backup-Password-R2!"))
        .unwrap();
    let backup = source_vault.create_backup(None).unwrap();
    source_vault.lock();

    let live = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(live.path().to_path_buf());
    let created = vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    vault
        .save_item(item("Live Login", "live-user", "Made-up-Live-Password-R2!"))
        .unwrap();
    vault.lock();

    let err = vault
        .restore_from_backup_with_interrupt(
            Path::new(&backup.path),
            "MasterPassword-BACKUP",
            &backup_created.secret_key,
            RestoreSwapInterrupt::CrashAfterDbReplaced,
        )
        .expect_err("simulated power cut must interrupt restore");
    assert!(err.to_string().to_lowercase().contains("power cut"));
    assert!(live.path().join("restore-in-progress.json").exists());

    let mut recovered = VaultService::for_tests(live.path().to_path_buf());
    let status = recovered.status().unwrap();
    let notice = status
        .restore_recovery_notice
        .expect("startup must surface a restore recovery notice");
    assert!(notice.to_lowercase().contains("previous vault"));
    assert!(!live.path().join("restore-in-progress.json").exists());

    recovered
        .unlock("Copper-Meadow-Lantern-91-TEST", Some(&created.secret_key))
        .expect("pre-restore vault must unlock after startup recovery");
    let items = recovered.list_items(Some("live-user"), None, None, false).unwrap();
    assert_eq!(items.len(), 1);
    let restored = recovered.get_item(&items[0].id).unwrap();
    assert_eq!(restored.payload.password, "Made-up-Live-Password-R2!");
    assert!(recovered.list_items(Some("backup-user"), None, None, false).unwrap().is_empty());
}

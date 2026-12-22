//! G: "Create fresh backup and delete old ones" must refresh the second folder
//! before deleting there, and must leave that folder alone if the drive is missing.

use std::fs;
use std::path::Path;

use strongbox_lib::backup;
use strongbox_lib::models::{Category, ItemPayload, VaultItem};
use strongbox_lib::vault::VaultService;

fn sample_item() -> VaultItem {
    VaultItem {
        id: String::new(),
        category: Category::Login,
        favorite: false,
        created_at: 0,
        updated_at: 0,
        unreadable: false,
        payload: ItemPayload {
            title: "Secondary Login".into(),
            username: "secondary-user".into(),
            password: "Made-up-Secondary-Password-31!".into(),
            ..Default::default()
        },
    }
}

fn backup_count(dir: &Path) -> usize {
    backup::list_backups_in(dir).unwrap().len()
}

#[test]
fn finding_g_refresh_writes_secondary_before_deleting_when_plugged_in() {
    let dir = tempfile::tempdir().unwrap();
    let secondary = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    vault.save_item(sample_item()).unwrap();
    let mut settings = vault.settings().unwrap();
    settings.backup_secondary_dir = secondary.path().display().to_string();
    vault.update_settings(settings).unwrap();

    vault.set_now_for_tests(1_700_000_000);
    vault.create_backup(None).unwrap();
    vault.create_secondary_backup().unwrap();
    vault.set_now_for_tests(1_700_086_400);
    vault.create_secondary_backup().unwrap();
    assert!(backup_count(secondary.path()) >= 2);

    vault.set_now_for_tests(1_700_172_800);
    vault.refresh_backups_after_password_change().unwrap();

    let remaining = backup::list_backups_in(secondary.path()).unwrap();
    assert_eq!(remaining.len(), 1, "secondary folder must keep the fresh backup");
    assert!(Path::new(&remaining[0].path).exists());
    vault.verify_listed_backup_for_tests(&remaining[0].path).unwrap();
}

#[test]
fn finding_g_refresh_does_not_delete_secondary_backups_when_drive_is_missing() {
    let dir = tempfile::tempdir().unwrap();
    let secondary = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    vault.save_item(sample_item()).unwrap();
    let mut settings = vault.settings().unwrap();
    settings.backup_secondary_dir = secondary.path().display().to_string();
    vault.update_settings(settings).unwrap();

    vault.set_now_for_tests(1_700_000_000);
    vault.create_secondary_backup().unwrap();
    vault.set_now_for_tests(1_700_086_400);
    vault.create_secondary_backup().unwrap();
    let before: Vec<_> = backup::list_backups_in(secondary.path())
        .unwrap()
        .into_iter()
        .map(|info| info.path)
        .collect();
    assert!(before.len() >= 2);

    let missing = dir.path().join("unplugged-usb");
    let mut settings = vault.settings().unwrap();
    settings.backup_secondary_dir = missing.display().to_string();
    vault.update_settings(settings).unwrap();

    let err = vault
        .refresh_backups_after_password_change()
        .expect_err("missing secondary drive must warn");
    let message = err.to_string().to_lowercase();
    assert!(message.contains("unplugged") || message.contains("missing"));

    for path in &before {
        assert!(Path::new(path).exists(), "old secondary backup must remain: {path}");
        assert!(Path::new(path).with_extension("header").exists());
    }
    assert_eq!(backup_count(secondary.path()), before.len());
    let _ = fs::metadata(secondary.path()).unwrap();
}

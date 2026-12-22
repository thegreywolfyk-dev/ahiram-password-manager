//! Behavioural tests for the nine smaller re-check items. Made-up data only.

use std::fs;
use std::path::Path;

use strongbox_lib::backup;
use strongbox_lib::models::{Category, ItemPayload, VaultItem};
use strongbox_lib::vault::VaultService;

fn item(title: &str, notes: &str) -> VaultItem {
    VaultItem {
        id: String::new(),
        category: Category::Login,
        favorite: false,
        created_at: 0,
        updated_at: 0,
        unreadable: false,
        payload: ItemPayload {
            title: title.into(),
            username: "smaller-user".into(),
            password: "Made-up-Smaller-Password-41!".into(),
            notes: notes.into(),
            ..Default::default()
        },
    }
}

#[test]
fn keep_last_backups_setting_governs_retention() {
    let day = 86_400_i64;
    let start = 1_700_000_000_i64;
    for requested in [0_u32, 1, 5] {
        let dir = tempfile::tempdir().unwrap();
        let mut vault = VaultService::for_tests(dir.path().to_path_buf());
        vault.set_now_for_tests(start);
        vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
        let mut settings = vault.settings().unwrap();
        settings.backup_keep = requested;
        let saved = vault.update_settings(settings).unwrap();
        assert!(
            saved.backup_keep >= 14,
            "saving Keep last backups={requested} must store at least 14, got {}",
            saved.backup_keep
        );

        vault.set_backup_keep_for_tests(requested);
        for offset in 0..40 {
            vault.set_now_for_tests(start + offset * day);
            vault.create_backup(None).unwrap();
        }
        let kept = vault.list_backups().unwrap();
        assert!(
            kept.len() >= 14,
            "Keep last backups={requested} must still keep at least 14 daily copies, got {}",
            kept.len()
        );
        let oldest = kept.iter().map(|backup| backup.created_at).min().unwrap();
        let newest = kept.iter().map(|backup| backup.created_at).max().unwrap();
        assert!(
            newest - oldest >= 14 * day,
            "monthly backups must survive Keep last backups={requested}"
        );
    }
}

#[test]
fn future_dated_backup_does_not_retrigger_daily_backup() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    let today = 1_700_000_000;
    let day = 86_400;
    vault.set_now_for_tests(today - 5 * day);
    vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    vault.set_now_for_tests(today + 10 * day);
    vault.create_backup(None).unwrap();
    vault.set_now_for_tests(today);
    vault.lock();

    let before = vault.backup_health();
    assert_eq!(
        before.newest_age_days,
        Some(5),
        "a future-dated backup must not look like a backup from today"
    );
    assert!(
        before.warnings.iter().any(|warning| warning.to_lowercase().contains("future")),
        "health must warn that a future-dated backup exists, got {:?}",
        before.warnings
    );

    let created = vault.run_daily_backup_if_needed().unwrap();
    assert!(created.is_some(), "today's daily backup must still be created");
    let second = vault.run_daily_backup_if_needed().unwrap();
    assert!(second.is_none(), "the same day must not write a second daily backup");

    let today_day = today.div_euclid(day);
    let today_count = vault
        .list_backups()
        .unwrap()
        .iter()
        .filter(|backup| backup.created_at.div_euclid(day) == today_day)
        .count();
    assert_eq!(today_count, 1, "exactly one backup from today");

    let after = vault.backup_health();
    assert_eq!(after.newest_age_days, Some(0));
    assert!(
        after.warnings.iter().any(|warning| warning.to_lowercase().contains("future")),
        "the future-dated backup warning stays after today's backup is written"
    );
}

#[test]
fn windows_backup_keep_path_is_case_insensitive() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    let created = vault.create_backup(None).unwrap();
    let mixed = created.path.to_uppercase();
    let primary = dir.path().join("backups");
    backup::delete_backups_except(&primary, Some(Path::new(&mixed))).unwrap();
    assert!(Path::new(&created.path).exists(), "a newly created backup must not be deleted because of path casing");
}

#[test]
fn item_detail_does_not_include_notes_until_reveal() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    let saved = vault.save_item(item("Notes Login", "made-up hidden note")).unwrap();
    let detail = vault.get_item_detail(&saved.id).unwrap();
    let json = serde_json::to_string(&detail).unwrap();
    assert!(!json.contains("made-up hidden note"));
    assert!(detail.notes.is_empty());
    assert!(detail.has_notes);
    assert_eq!(vault.reveal_secret(&saved.id, "notes").unwrap(), "made-up hidden note");
}

#[test]
fn csv_export_errors_when_an_item_is_unreadable() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    let saved = vault.save_item(item("Broken Export", "note")).unwrap();
    vault.corrupt_item_payload_for_tests(&saved.id).unwrap();
    vault.lock();
    vault.unlock("Copper-Meadow-Lantern-91-TEST", None).unwrap();
    let dest = dir.path().join("export.csv");
    let blocked = vault.export_plaintext_csv(&dest).unwrap();
    assert!(blocked.needs_skip_confirmation, "unreadable items must not export as blanks");
    assert_eq!(blocked.damaged_items.len(), 1);
    assert_eq!(blocked.damaged_items[0].id, saved.id);
    assert!(!dest.exists() || fs::read_to_string(&dest).unwrap().trim().is_empty());
}

#[test]
fn debug_data_dir_override_is_honoured_at_runtime() {
    let dir = tempfile::tempdir().unwrap();
    std::env::set_var("STRONGBOX_DATA_DIR", dir.path());
    let resolved = strongbox_lib::paths::data_dir().unwrap();
    assert_eq!(resolved, dir.path());
    std::env::remove_var("STRONGBOX_DATA_DIR");
}

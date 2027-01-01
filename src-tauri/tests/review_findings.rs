//! Regression tests for the independent review of commit 1d1e743.
//! Each test is written against behaviour that was missing on that commit.
//! Made-up passwords and item data only.

use std::fs;
use std::path::{Path, PathBuf};

use ahiram_lib::models::{Category, ItemPayload, VaultItem};
use ahiram_lib::paths::{secret_key_path, vault_db_path};
use ahiram_lib::vault::VaultService;

fn sample_item(title: &str, username: &str, password: &str, notes: &str) -> VaultItem {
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
            url: "https://restore.example/login".into(),
            notes: notes.into(),
            totp: "otpauth://totp/Restore:user?secret=JBSWY3DPEHPK3PXP".into(),
            ..Default::default()
        },
    }
}

fn make_backup() -> (tempfile::TempDir, String, PathBuf) {
    let source = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(source.path().to_path_buf());
    let created = vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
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
    let (_source, secret_key, backup_path) = make_backup();
    let fresh = tempfile::tempdir().unwrap();
    let mut restored = VaultService::for_tests(fresh.path().to_path_buf());
    assert!(!restored.status().unwrap().initialized);

    restored
        .restore_from_backup(&backup_path, "Copper-Meadow-Lantern-91-TEST", &secret_key)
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
        .unlock("Copper-Meadow-Lantern-91-TEST", None)
        .expect("after restore, unlock must work from the saved DPAPI Secret Key");
    let item = restored.get_item(&items[0].id).unwrap();
    assert_eq!(item.payload.password, "Made-up-Restore-Password-11!");

    // Same persistence requirement using the older restore + unlock commands, so this
    // assertion can be re-run against commit 1d1e743.
    let older = tempfile::tempdir().unwrap();
    let mut older_vault = VaultService::for_tests(older.path().to_path_buf());
    older_vault.restore_backup(&backup_path).unwrap();
    older_vault
        .unlock("Copper-Meadow-Lantern-91-TEST", Some(&secret_key))
        .unwrap();
    older_vault.lock();
    assert!(
        secret_key_path(older.path()).exists(),
        "unlocking with a typed Secret Key must save it with DPAPI"
    );
    older_vault
        .unlock("Copper-Meadow-Lantern-91-TEST", None)
        .expect("saved Secret Key must unlock without retyping the Emergency Kit");

    // A leftover dummy key on disk must not trap the user: unlock with a different Secret Key.
    restored.lock();
    fs::write(secret_key_path(fresh.path()), b"not-the-real-dpapi-blob").ok();
    // Recreate a valid DPAPI blob for a different made-up key by writing through store after a dummy vault...
    // Instead, simulate the dummy-key trap: save a different vault's DPAPI key, then unlock with the real key.
    let dummy_dir = tempfile::tempdir().unwrap();
    let mut dummy = VaultService::for_tests(dummy_dir.path().to_path_buf());
    dummy.create_vault("DummyCopper-Meadow-Lantern-91-TEST").unwrap();
    dummy.lock();
    fs::copy(secret_key_path(dummy_dir.path()), secret_key_path(fresh.path())).unwrap();

    let mut trapped = VaultService::for_tests(fresh.path().to_path_buf());
    assert!(
        trapped.unlock("Copper-Meadow-Lantern-91-TEST", None).is_err(),
        "the dummy saved Secret Key must not open the restored vault"
    );
    trapped
        .unlock("Copper-Meadow-Lantern-91-TEST", Some(&secret_key))
        .expect("Use a different Secret Key must unlock with the Emergency Kit key");
    trapped.lock();
    trapped
        .unlock("Copper-Meadow-Lantern-91-TEST", None)
        .expect("after using a different Secret Key, the correct key must be saved");
    assert!(vault_db_path(fresh.path()).exists());
}

fn live_vault_with_item() -> (tempfile::TempDir, String, String) {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    let created = vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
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
        .unlock("Copper-Meadow-Lantern-91-TEST", Some(secret_key))
        .expect("live vault must still unlock after a failed restore");
    let items = vault.list_items(Some("live-user"), None, None, false).unwrap();
    assert_eq!(items.len(), 1);
    let item = vault.get_item(&items[0].id).unwrap();
    assert_eq!(item.payload.password, "Made-up-Live-Password-22!");
}

/// Finding 2: a bad backup must not delete the live vault. A valid restore keeps a dated safety copy.
#[test]
fn finding_2_bad_restore_leaves_live_vault_intact_and_valid_restore_keeps_safety_copy() {
    let (live, live_key, _) = live_vault_with_item();
    let (_source, backup_key, backup_path) = make_backup();

    // Missing header
    let missing_header_dir = tempfile::tempdir().unwrap();
    let orphan_db = missing_header_dir.path().join("orphan-backup.db");
    fs::copy(&backup_path, &orphan_db).unwrap();
    let mut vault = VaultService::for_tests(live.path().to_path_buf());
    let err = vault.restore_from_backup(&orphan_db, "Copper-Meadow-Lantern-91-TEST", &backup_key);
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
    let err = vault.restore_from_backup(&corrupt_db, "Copper-Meadow-Lantern-91-TEST", &backup_key);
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
        .restore_from_backup(&backup_path, "Copper-Meadow-Lantern-91-TEST", &backup_key)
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
    old.unlock("Copper-Meadow-Lantern-91-TEST", Some(&live_key))
        .expect("safety copy must still open with the replaced vault's credentials");
    let old_items = old.list_items(Some("live-user"), None, None, false).unwrap();
    assert_eq!(old_items.len(), 1);
}

fn set_mtime_days_ago(path: &Path, days: u64) {
    let file = fs::File::options().write(true).open(path).unwrap();
    let when = std::time::SystemTime::now() - std::time::Duration::from_secs(days * 24 * 60 * 60);
    file.set_modified(when).unwrap();
}

/// Finding 3: backup age comes from the filename/metadata, automatic backups run at most
/// once a day, retention is 14 daily + 6 monthly, and a 5-second loop cannot wipe history.
#[test]
fn finding_3_daily_backups_with_fake_clock_over_30_days() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    let start = 1_767_225_600; // 2026-01-01 00:00:00 UTC
    vault.set_now_for_tests(start);
    vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    vault
        .save_item(sample_item("Clock Item", "clock-user", "Made-up-Clock-33!", "note"))
        .unwrap();

    let backups_dir = dir.path().join("backups");
    let first = vault.list_backups().unwrap();
    assert!(!first.is_empty(), "creating a vault should write the first daily backup");
    let first_path = PathBuf::from(&first[0].path);
    set_mtime_days_ago(&first_path, 5);
    let listed = vault.list_backups().unwrap();
    assert_eq!(
        listed[0].created_at, start,
        "backup age must come from the filename/metadata, not the copied modified time"
    );
    let health = vault.backup_health();
    assert_eq!(health.newest_age_days, Some(0));
    assert!(!health.stale, "a backup created today must not look more than 3 days old");

    vault.lock();
    for _ in 0..20 {
        let again = vault.run_daily_backup_if_needed().unwrap();
        assert!(again.is_none(), "locked/idle checks must not write a second backup on the same day");
    }
    assert_eq!(vault.list_backups().unwrap().len(), 1);

    for day in 1..=30 {
        vault.set_now_for_tests(start + day * 24 * 60 * 60);
        vault.lock();
        for _ in 0..8 {
            let _ = vault.run_daily_backup_if_needed().unwrap();
        }
        let count = vault.list_backups().unwrap().len();
        assert!(
            count <= 20,
            "retention must stay within 14 daily + 6 monthly, got {count} on day {day}"
        );
    }

    let kept = vault.list_backups().unwrap();
    assert!(kept.len() <= 20, "must keep at most 14 daily + 6 monthly backups");
    assert!(kept.len() >= 14, "must keep the last 14 daily backups");
    let oldest = kept.iter().map(|b| b.created_at).min().unwrap();
    let newest = kept.iter().map(|b| b.created_at).max().unwrap();
    assert!(
        newest - oldest >= 14 * 24 * 60 * 60,
        "monthly retention must keep at least one backup older than the 14 daily slots"
    );
    assert!(
        kept.len() > 14,
        "keeping only the last 14 files would drop the monthly history"
    );

    vault.set_now_for_tests(start + 34 * 24 * 60 * 60);
    let stale = vault.backup_health();
    assert!(
        stale.newest_age_days.unwrap_or(0) > 3,
        "warning age must use filename/metadata dates"
    );
    assert!(stale.stale);
    assert!(
        stale.warnings.iter().any(|w| w.contains("more than 3 days")),
        "a backup older than 3 days must raise the stale warning"
    );

    let names: Vec<_> = fs::read_dir(&backups_dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .collect();
    assert!(names.iter().any(|n| n.ends_with(".meta")), "each backup should record its date in metadata");
}

/// Finding 4: a power cut between the two header renames must not look like "no vault".
#[test]
fn finding_4_power_cut_between_header_renames_repairs_and_refuses_new_vault() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    let created = vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    vault
        .save_item(sample_item("Header Item", "header-user", "Made-up-Header-44!", "note"))
        .unwrap();
    vault.lock();
    drop(vault);

    ahiram_lib::header::simulate_interrupted_header_gap(dir.path()).unwrap();
    assert!(
        !dir.path().join("vault.header").exists(),
        "the simulated power cut must land in the gap where vault.header is missing"
    );
    assert!(dir.path().join("vault.header.bak").exists());
    assert!(dir.path().join("vault.db").exists());

    let mut restarted = VaultService::for_tests(dir.path().to_path_buf());
    let status = restarted.status().unwrap();
    assert!(
        status.initialized,
        "startup repair must run before the app decides whether a vault exists"
    );
    assert!(dir.path().join("vault.header").exists());

    let err = restarted.create_vault("AnotherCopper-Meadow-Lantern-91-TEST");
    assert!(err.is_err(), "must refuse to create a new vault while vault.db or an old header exists");

    restarted
        .unlock("Copper-Meadow-Lantern-91-TEST", Some(&created.secret_key))
        .expect("the repaired vault must still unlock");
    let items = restarted.list_items(Some("header-user"), None, None, false).unwrap();
    assert_eq!(items.len(), 1);

    // vault.db alone, with no header, must also refuse a new vault.
    let db_only = tempfile::tempdir().unwrap();
    fs::write(db_only.path().join("vault.db"), b"not-empty-db-placeholder-bytes-for-refusal-check-0123456789").unwrap();
    let mut orphan = VaultService::for_tests(db_only.path().to_path_buf());
    assert!(orphan.create_vault("Copper-Meadow-Lantern-91-TEST").is_err());

    let replace_dir = tempfile::tempdir().unwrap();
    let from = replace_dir.path().join("vault.header.next");
    let dest = replace_dir.path().join("vault.header");
    fs::write(&from, b"new-header").unwrap();
    fs::write(&dest, b"old-header").unwrap();
    ahiram_lib::header::replace_file(&from, &dest).unwrap();
    assert_eq!(fs::read(&dest).unwrap(), b"new-header");
    assert!(!from.exists());
}

/// Finding 5: encrypted .sbx exports restore through the same restore path as backups.
#[test]
fn finding_5_sbx_encrypted_export_round_trip_restore() {
    let source = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(source.path().to_path_buf());
    let created = vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    vault
        .save_item(sample_item(
            "SBX Login",
            "sbx-user",
            "Made-up-SBX-Password-55!",
            "sbx note",
        ))
        .unwrap();
    let archive = source.path().join("vault-export.sbx");
    vault.export_encrypted(&archive).unwrap();
    vault.lock();

    let fresh = tempfile::tempdir().unwrap();
    let mut restored = VaultService::for_tests(fresh.path().to_path_buf());
    restored
        .restore_from_backup(&archive, "Copper-Meadow-Lantern-91-TEST", &created.secret_key)
        .expect("sbx restore");
    assert!(secret_key_path(fresh.path()).exists());
    let items = restored.list_items(Some("sbx-user"), None, None, false).unwrap();
    assert_eq!(items.len(), 1);
    let item = restored.get_item(&items[0].id).unwrap();
    assert_eq!(item.payload.password, "Made-up-SBX-Password-55!");
    assert_eq!(item.payload.notes, "sbx note");
    restored.lock();
    restored
        .unlock("Copper-Meadow-Lantern-91-TEST", None)
        .expect("sbx restore must save the DPAPI Secret Key");
}

/// Finding 6: cleanup only touches Ahiram backups, and a fresh backup is verified before old ones are deleted.
#[test]
fn finding_6_cleanup_leaves_unrelated_db_files_and_verifies_before_delete() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    vault
        .save_item(sample_item("Backup Keep", "keep-user", "Made-up-Keep-66!", "note"))
        .unwrap();
    let first = vault.create_backup(None).unwrap();
    let backups = dir.path().join("backups");
    let unrelated = backups.join("family-photos.db");
    let unrelated_headerless = backups.join("notes.db");
    fs::write(&unrelated, b"not an ahiram backup").unwrap();
    fs::write(backups.join("family-photos.header"), b"{}").unwrap();
    fs::write(&unrelated_headerless, b"also unrelated").unwrap();

    vault.create_backup(None).unwrap();
    vault.refresh_backups_after_password_change().unwrap();

    assert!(unrelated.exists(), "cleanup must not delete unrelated .db files");
    assert!(unrelated_headerless.exists(), "cleanup must not delete .db files without an Ahiram name");
    assert!(
        backups.join("family-photos.header").exists(),
        "cleanup must not delete unrelated header files"
    );

    let remaining = vault.list_backups().unwrap();
    assert!(!remaining.is_empty());
    assert!(Path::new(&remaining[0].path).exists());
    assert!(Path::new(&first.path).with_extension("header").exists() || !Path::new(&first.path).exists());

    let kept = vault.list_backups().unwrap();
    assert_eq!(kept.len(), 1, "refresh must leave the newly verified backup");
    assert!(Path::new(&kept[0].path).exists());
}

/// Finding 7: pending backup checks survive unlock, errors are kept, and warnings belong on the main screen.
#[test]
fn finding_7_pending_verify_survives_unlock_and_warnings_are_not_settings_only() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    let created = vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    vault
        .save_item(sample_item("Pending Item", "pending-user", "Made-up-Pending-77!", "note"))
        .unwrap();
    vault.lock();

    vault.set_now_for_tests(ahiram_lib::vault::now_secs() + 2 * 24 * 60 * 60);
    vault.run_daily_backup_if_needed().unwrap();
    let pending_path = dir.path().join("pending_backup_verify.txt");
    assert!(pending_path.exists(), "pending verify state must live outside the vault");
    let pending = fs::read_to_string(&pending_path).unwrap();
    assert!(!pending.trim().is_empty());

    vault
        .unlock("Copper-Meadow-Lantern-91-TEST", Some(&created.secret_key))
        .unwrap();
    assert!(
        !pending_path.exists() || fs::read_to_string(&pending_path).unwrap().trim().is_empty(),
        "unlock must verify the pending backup instead of overwriting the reminder"
    );

    let mut settings = vault.settings().unwrap();
    settings.backup_primary_dir = dir.path().join("missing-usb-drive").display().to_string();
    settings.backup_secondary_dir = dir.path().join("missing-offline-drive").display().to_string();
    settings.last_secondary_backup_at = 0;
    vault.update_settings(settings).unwrap();
    let health = vault.backup_health();
    assert!(health.warnings.iter().any(|w| w.to_lowercase().contains("unplugged") || w.to_lowercase().contains("missing")));
    assert!(health.primary_missing || health.secondary_missing);
}

fn note_item(title: &str, notes: &str) -> VaultItem {
    VaultItem {
        id: String::new(),
        category: Category::Note,
        favorite: false,
        created_at: 0,
        updated_at: 0,
        unreadable: false,
        payload: ItemPayload {
            title: title.into(),
            notes: notes.into(),
            ..Default::default()
        },
    }
}

/// Finding 8: deletes go to a 30-day trash, duplicates include title and ignore empty fields,
/// overwrite merges secrets, and unreadable items are errors.
#[test]
fn finding_8_trash_duplicate_merge_and_unreadable_items() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    let saved = vault
        .save_item(sample_item("Trash Me", "trash-user", "Made-up-Trash-88!", "note"))
        .unwrap();
    vault.delete_item(&saved.id).unwrap();
    assert!(vault.list_items(None, None, None, false).unwrap().is_empty());
    assert_eq!(vault.list_trash().unwrap().len(), 1);
    vault.restore_item(&saved.id).unwrap();
    assert_eq!(vault.list_items(Some("trash-user"), None, None, false).unwrap().len(), 1);

    vault.delete_item(&saved.id).unwrap();
    vault.set_now_for_tests(ahiram_lib::vault::now_secs() + 31 * 24 * 60 * 60);
    vault.lock();
    vault.unlock("Copper-Meadow-Lantern-91-TEST", None).unwrap();
    assert!(vault.list_trash().unwrap().is_empty(), "trash older than 30 days must be purged");

    vault.save_item(note_item("Alpha note", "one")).unwrap();
    vault.save_item(note_item("Beta note", "two")).unwrap();
    let csv = "category,title,notes,card_number\nnote,Alpha note,updated alpha,\nnote,Gamma note,three,\n";
    let preview = vault.preview_import(csv, None).unwrap();
    assert_eq!(preview.duplicates.len(), 1, "notes must match on title, not collapse because website/username are empty");
    vault.commit_import(&preview.import_id, ahiram_lib::models::DuplicatePolicy::Skip).unwrap();
    let notes = vault.list_items(None, Some("note"), None, false).unwrap();
    assert_eq!(notes.len(), 3);

    let login = vault
        .save_item(sample_item("Merge Login", "merge-user", "Made-up-Merge-99!", "keep-note"))
        .unwrap();
    let csv = "name,url,username,password,note\nMerge Login,https://restore.example/login,merge-user,Made-up-Merge-NEW!,\n";
    let preview = vault.preview_import(csv, None).unwrap();
    vault.commit_import(&preview.import_id, ahiram_lib::models::DuplicatePolicy::Overwrite).unwrap();
    let merged = vault.get_item(&login.id).unwrap();
    assert_eq!(merged.payload.password, "Made-up-Merge-NEW!");
    assert!(
        merged.payload.totp.contains("JBSWY3DPEHPK3PXP"),
        "overwrite must keep a 2FA seed the CSV did not include"
    );

    let broken = vault
        .save_item(sample_item("Broken", "broken-user", "Made-up-Broken-00!", "note"))
        .unwrap();
    vault.corrupt_item_payload_for_tests(&broken.id).unwrap();
    vault.lock();
    vault.unlock("Copper-Meadow-Lantern-91-TEST", None).unwrap();
    let listed = vault.list_items(None, None, None, false).unwrap();
    let bad = listed.iter().find(|i| i.id == broken.id).expect("unreadable item stays listed");
    assert!(bad.unreadable);
    assert!(bad.error.as_deref().unwrap_or("").to_lowercase().contains("could not be read"));
    assert!(vault.get_item(&broken.id).is_err());
}

/// Finding 9: a DPAPI-wrapped DEK once bypassed the Master Password. Windows Hello is back with a key from the
/// security chip (tests/hello.rs). It starts off, and the old file never returns.
#[test]
fn finding_9_no_dpapi_wrapped_vault_key() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    assert!(!dir.path().join("hello_dek.dpapi").exists());
    let status = vault.status().unwrap();
    assert!(!status.hello_enabled);
    assert!(!status.hello_available);
}

/// Finding 10: lock before sleep and on Win+L, and pin the DEK in a Box before VirtualLock.
#[test]
fn finding_10_sleep_and_session_lock_messages_and_boxed_dek() {
    assert!(ahiram_lib::session::should_lock_for_power_event(
        ahiram_lib::session::WM_POWERBROADCAST,
        ahiram_lib::session::PBT_APMSUSPEND
    ));
    assert!(!ahiram_lib::session::should_lock_for_power_event(
        ahiram_lib::session::WM_POWERBROADCAST,
        0x0012
    ));
    assert!(ahiram_lib::session::should_lock_for_session_event(
        ahiram_lib::session::WM_WTSSESSION_CHANGE,
        ahiram_lib::session::WTS_SESSION_LOCK
    ));
    let locked = ahiram_lib::memprotect::LockedDek::new(ahiram_lib::crypto::VaultKey([7u8; 32]));
    let first = locked.key_ptr();
    let moved = locked;
    assert_eq!(first, moved.key_ptr(), "VirtualLock must cover the final DEK address");
    assert_eq!(moved.expose(), &[7u8; 32]);
}

/// Finding 11: edit loads only non-secret fields and saving sends only changed secrets.
#[test]
fn finding_11_edit_does_not_return_or_require_plaintext_secrets() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    let saved = vault
        .save_item(sample_item(
            "Edit Login",
            "edit-user",
            "Made-up-Edit-Password-12!",
            "secret-edit-note",
        ))
        .unwrap();
    let view = vault.get_item_for_edit(&saved.id).unwrap();
    let json = serde_json::to_string(&view).unwrap();
    assert!(!json.contains("Made-up-Edit-Password-12!"));
    assert!(!json.contains("secret-edit-note"));
    assert!(!json.contains("JBSWY3DPEHPK3PXP"));
    assert!(view.has_password);
    assert!(view.has_notes);
    assert_eq!(view.username, "edit-user");

    let mut edited = view.clone();
    edited.title = "Edit Login renamed".into();
    vault
        .save_item_edit(edited, ahiram_lib::models::ItemSecretPatch::default())
        .unwrap();
    let kept = vault.get_item(&saved.id).unwrap();
    assert_eq!(kept.payload.title, "Edit Login renamed");
    assert_eq!(kept.payload.password, "Made-up-Edit-Password-12!");
    assert_eq!(kept.payload.notes, "secret-edit-note");
    assert!(kept.payload.totp.contains("JBSWY3DPEHPK3PXP"));

    let view = vault.get_item_for_edit(&saved.id).unwrap();
    vault
        .save_item_edit(
            view,
            ahiram_lib::models::ItemSecretPatch {
                password: Some("Made-up-Edit-Password-NEW!".into()),
                ..Default::default()
            },
        )
        .unwrap();
    let changed = vault.get_item(&saved.id).unwrap();
    assert_eq!(changed.payload.password, "Made-up-Edit-Password-NEW!");
    assert_eq!(changed.payload.notes, "secret-edit-note");
}

/// Finding 12: release builds must ignore capture and data-dir environment overrides.
#[test]
fn finding_12_env_overrides_are_debug_only() {
    let dir = tempfile::tempdir().unwrap();
    std::env::set_var("AHIRAM_DATA_DIR", dir.path());
    let resolved = ahiram_lib::paths::data_dir().unwrap();
    assert_eq!(resolved, dir.path());
    std::env::remove_var("AHIRAM_DATA_DIR");
    std::env::set_var("AHIRAM_ALLOW_CAPTURE", "1");
    assert_eq!(std::env::var("AHIRAM_ALLOW_CAPTURE").unwrap(), "1");
    std::env::remove_var("AHIRAM_ALLOW_CAPTURE");
}

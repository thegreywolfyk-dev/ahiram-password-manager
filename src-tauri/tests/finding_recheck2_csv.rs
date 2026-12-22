//! RECHECK-2 item 8: CSV export reports damaged items by name/id and can skip them.
//! Made-up passwords and item data only.

use std::fs;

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
            url: "https://csv-skip.example/login".into(),
            notes: "made-up csv skip note".into(),
            ..Default::default()
        },
    }
}

#[test]
fn recheck2_csv_export_reports_and_skips_damaged_items() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    vault.save_item(item("Healthy Login", "healthy-user", "Made-up-Healthy-Password-R2!")).unwrap();
    let damaged = vault.save_item(item("Damaged Login", "damaged-user", "Made-up-Damaged-Password-R2!")).unwrap();
    vault.corrupt_item_payload_for_tests(&damaged.id).unwrap();
    vault.lock();
    vault.unlock("Copper-Meadow-Lantern-91-TEST", None).unwrap();

    let csv_path = dir.path().join("vault-export.csv");
    let blocked = vault.export_plaintext_csv(&csv_path).unwrap();
    assert!(blocked.needs_skip_confirmation);
    assert_eq!(blocked.damaged_items.len(), 1);
    assert_eq!(blocked.damaged_items[0].id, damaged.id);
    assert!(
        blocked.damaged_items[0].title.contains("Damaged")
            || blocked.damaged_items[0].title.contains("Unreadable")
            || blocked.warning.contains(&damaged.id)
    );
    assert!(!csv_path.exists(), "export must not write until damaged items are skipped");

    let exported = vault.export_plaintext_csv_with_skip(&csv_path, true).unwrap();
    assert!(!exported.needs_skip_confirmation);
    assert_eq!(exported.skipped_items.len(), 1);
    assert_eq!(exported.skipped_items[0].id, damaged.id);
    let csv = fs::read_to_string(&csv_path).unwrap();
    assert!(csv.contains("Healthy Login"));
    assert!(csv.contains("Made-up-Healthy-Password-R2!"));
    assert!(!csv.contains("Made-up-Damaged-Password-R2!"));
    assert!(exported.warning.contains(&damaged.id));
}

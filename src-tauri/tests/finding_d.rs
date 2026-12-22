//! D: an unreadable saved Secret Key must not block unlock or a Master Password change
//! when the user types the right Secret Key. Made-up data only.

use strongbox_lib::models::{Category, ItemPayload, VaultItem};
use strongbox_lib::paths::secret_key_path;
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
            title: "Saved Key Login".into(),
            username: "saved-key-user".into(),
            password: "Made-up-Saved-Key-Password-13!".into(),
            url: "https://saved-key.example/login".into(),
            notes: "made-up saved-key note".into(),
            ..Default::default()
        },
    }
}

#[test]
fn finding_d_unreadable_saved_secret_key_still_unlocks_and_changes_password_when_typed() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    let created = vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    vault.save_item(sample_item()).unwrap();
    vault.lock();

    std::fs::write(secret_key_path(dir.path()), b"this-is-not-a-dpapi-blob").unwrap();
    assert!(
        !vault.stored_secret_key_available(),
        "an unreadable saved Secret Key must be treated as missing"
    );

    vault
        .unlock("Copper-Meadow-Lantern-91-TEST", Some(&created.secret_key))
        .expect("typed Secret Key must unlock even when the saved key cannot be read");
    let items = vault.list_items(Some("saved-key-user"), None, None, false).unwrap();
    assert_eq!(items.len(), 1);

    std::fs::write(secret_key_path(dir.path()), b"still-not-a-dpapi-blob").unwrap();
    vault
        .change_master_password(
            "Copper-Meadow-Lantern-91-TEST",
            "MasterPassword-NEW-TEST",
            Some(&created.secret_key),
        )
        .expect("typed Secret Key must allow a Master Password change when the saved key is unreadable");
    vault.lock();
    vault
        .unlock("MasterPassword-NEW-TEST", Some(&created.secret_key))
        .expect("the new Master Password must unlock with the typed Secret Key");

    let backup = vault.create_backup(None).unwrap();
    vault.lock();
    std::fs::write(secret_key_path(dir.path()), b"corrupt-again").unwrap();
    vault
        .restore_from_backup(
            std::path::Path::new(&backup.path),
            "MasterPassword-NEW-TEST",
            &created.secret_key,
        )
        .expect("restore must finish even when the saved Secret Key is unreadable");
}

//! Finding 16: changing the Master Password can also replace the vault key.
//! Made-up passwords and item data only.

use strongbox_lib::crypto::VaultKey;
use strongbox_lib::db;
use strongbox_lib::models::{Category, ItemPayload, VaultItem};
use strongbox_lib::paths::vault_db_path;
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
            title: "Rekey Login".into(),
            username: "rekey-user".into(),
            password: "Made-up-Rekey-Password-16!".into(),
            url: "https://rekey.example/login".into(),
            notes: "made-up rekey note".into(),
            ..Default::default()
        },
    }
}

#[test]
fn finding_16_rekey_on_password_change_retires_the_old_dek() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    let created = vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    vault.save_item(sample_item()).unwrap();
    let old_dek = vault.dek_bytes_for_tests().unwrap();

    vault
        .change_master_password_and_rotate_key(
            "Copper-Meadow-Lantern-91-TEST",
            "MasterPassword-NEW-TEST",
            Some(&created.secret_key),
            true,
        )
        .unwrap();

    let new_dek = vault.dek_bytes_for_tests().unwrap();
    assert_ne!(old_dek, new_dek, "re-keying must produce a new vault key");

    let old_key = VaultKey::from_slice(&old_dek).unwrap();
    assert!(
        db::open_encrypted(&vault_db_path(dir.path()), &old_key).is_err(),
        "the old vault key must not open the current vault"
    );

    let items = vault.list_items(Some("rekey-user"), None, None, false).unwrap();
    assert_eq!(items.len(), 1);
    let item = vault.get_item(&items[0].id).unwrap();
    assert_eq!(item.payload.password, "Made-up-Rekey-Password-16!");
    assert_eq!(item.payload.notes, "made-up rekey note");

    vault.lock();
    vault
        .unlock("MasterPassword-NEW-TEST", Some(&created.secret_key))
        .expect("the new Master Password and Secret Key must open every item");
    let restored = vault.get_item(&items[0].id).unwrap();
    assert_eq!(restored.payload.password, "Made-up-Rekey-Password-16!");
}

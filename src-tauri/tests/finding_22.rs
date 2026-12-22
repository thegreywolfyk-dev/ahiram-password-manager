//! Finding 22: saving an item must not materialize unrelated item secrets, and
//! zeroizing wrappers must clear their buffers.
//! Made-up passwords and item data only.

use strongbox_lib::db;
use strongbox_lib::models::{Category, ItemPayload, SecretText, VaultItem};
use strongbox_lib::vault::VaultService;
use zeroize::Zeroize;

fn sample_item(title: &str, username: &str, password: &str) -> VaultItem {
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
            url: "https://zeroize.example/login".into(),
            notes: "made-up zeroize note".into(),
            ..Default::default()
        },
    }
}

#[test]
fn finding_22_save_does_not_materialize_unrelated_item_secrets() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    vault.save_item(sample_item("First", "first-user", "Made-up-First-Password-22!")).unwrap();
    vault.save_item(sample_item("Second", "second-user", "Made-up-Second-Password-22!")).unwrap();

    db::reset_full_item_materializations_for_tests();
    vault
        .save_item(sample_item("Third", "third-user", "Made-up-Third-Password-22!"))
        .unwrap();
    assert_eq!(
        db::full_item_materializations_for_tests(),
        0,
        "saving an item must not decrypt unrelated item secrets into plaintext structs"
    );

    let items = vault.list_items(Some("first-user"), None, None, false).unwrap();
    assert_eq!(items.len(), 1);
    assert_eq!(
        db::full_item_materializations_for_tests(),
        0,
        "listing summaries must not materialize full item secrets"
    );
    let item = vault.get_item(&items[0].id).unwrap();
    assert_eq!(item.payload.password, "Made-up-First-Password-22!");
    assert!(db::full_item_materializations_for_tests() >= 1);
}

#[test]
fn finding_22_zeroizing_wrappers_clear_their_buffers() {
    let mut secret = SecretText::from("made-up-zeroize-buffer-22");
    assert_eq!(secret.as_str(), "made-up-zeroize-buffer-22");
    secret.zeroize();
    assert!(
        secret.is_empty() || secret.as_bytes().iter().all(|byte| *byte == 0),
        "SecretText must clear its buffer when zeroized"
    );

    let mut password = zeroize::Zeroizing::new("Copper-Meadow-Lantern-91-TEST".to_string());
    password.zeroize();
    assert!(
        password.is_empty() || password.as_bytes().iter().all(|byte| *byte == 0),
        "Zeroizing Master Password buffers must clear on wipe"
    );
}

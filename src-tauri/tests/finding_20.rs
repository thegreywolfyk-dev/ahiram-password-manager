//! Finding 20: Save backup as writes verified backup files into a chosen folder.
//! Made-up passwords and item data only.

use std::fs;
use std::path::Path;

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
            title: "Folder Backup Login".into(),
            username: "folder-user".into(),
            password: "Made-up-Folder-Password-20!".into(),
            url: "https://folder.example/login".into(),
            notes: "made-up folder backup note".into(),
            ..Default::default()
        },
    }
}

#[test]
fn finding_20_save_backup_as_writes_verified_files_into_the_chosen_folder() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    vault.save_item(sample_item()).unwrap();

    let chosen = tempfile::tempdir().unwrap();
    let info = vault
        .create_backup(Some(chosen.path()))
        .expect("Save backup as must write into the chosen folder");
    let backup_db = Path::new(&info.path);
    assert!(backup_db.starts_with(chosen.path()));
    assert!(backup_db.exists());
    assert!(backup_db.with_extension("header").exists());
    assert!(
        chosen.path().is_dir(),
        "the chosen destination must remain a folder"
    );
    assert!(
        !chosen.path().join("strongbox-backup.db").is_dir(),
        "Save backup as must not create a folder named like a .db file"
    );
    vault.verify_listed_backup_for_tests(&info.path).unwrap();

    let file_dest = chosen.path().join("strongbox-backup.db");
    let err = vault
        .create_backup(Some(&file_dest))
        .expect_err("a .db filename must be refused");
    assert!(err.to_string().to_lowercase().contains("folder"));
    assert!(!file_dest.is_dir());
    let leftover: Vec<_> = fs::read_dir(chosen.path())
        .unwrap()
        .map(|entry| entry.unwrap().path())
        .collect();
    assert!(leftover.iter().any(|path| path.extension().and_then(|s| s.to_str()) == Some("db")));
}

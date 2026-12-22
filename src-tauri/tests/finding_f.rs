//! F: a failure at each restore-swap step must leave the live vault and saved
//! Secret Key intact and unlockable. Made-up data only.

use std::fs;
use std::path::Path;

use strongbox_lib::backup::RestoreSwapInterrupt;
use strongbox_lib::models::{Category, ItemPayload, VaultItem};
use strongbox_lib::paths::secret_key_path;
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
            url: "https://restore-swap.example/login".into(),
            notes: "made-up restore-swap note".into(),
            ..Default::default()
        },
    }
}

fn assert_live_intact(dir: &Path, secret_key: &str, key_bytes: &[u8]) {
    assert_eq!(fs::read(secret_key_path(dir)).unwrap(), key_bytes);
    let mut vault = VaultService::for_tests(dir.to_path_buf());
    vault
        .unlock("Copper-Meadow-Lantern-91-TEST", Some(secret_key))
        .expect("live vault must still unlock after a failed restore swap");
    let items = vault.list_items(Some("live-swap-user"), None, None, false).unwrap();
    assert_eq!(items.len(), 1);
    let live = vault.get_item(&items[0].id).unwrap();
    assert_eq!(live.payload.password, "Made-up-Live-Swap-Password-21!");
}

#[test]
fn finding_f_restore_swap_failure_rolls_back_at_each_step() {
    let source = tempfile::tempdir().unwrap();
    let mut source_vault = VaultService::for_tests(source.path().to_path_buf());
    let backup_created = source_vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    source_vault
        .save_item(item("Backup Login", "backup-swap-user", "Made-up-Backup-Swap-Password-22!"))
        .unwrap();
    let backup = source_vault.create_backup(None).unwrap();
    source_vault.lock();

    for interrupt in [
        RestoreSwapInterrupt::AfterSafetyCopy,
        RestoreSwapInterrupt::AfterDbReplaced,
        RestoreSwapInterrupt::AfterHeaderReplaced,
    ] {
        let live = tempfile::tempdir().unwrap();
        let mut vault = VaultService::for_tests(live.path().to_path_buf());
        let created = vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
        vault
            .save_item(item("Live Login", "live-swap-user", "Made-up-Live-Swap-Password-21!"))
            .unwrap();
        vault.lock();
        let key_bytes = fs::read(secret_key_path(live.path())).unwrap();

        let err = vault
            .restore_from_backup_with_interrupt(
                Path::new(&backup.path),
                "Copper-Meadow-Lantern-91-TEST",
                &backup_created.secret_key,
                interrupt,
            )
            .expect_err("injected restore swap failure must be reported");
        let message = err.to_string();
        assert!(
            message.contains("Safety copy is at"),
            "failure must report the safety copy path, got {message}"
        );
        let safety = live
            .path()
            .read_dir()
            .unwrap()
            .filter_map(|entry| entry.ok())
            .map(|entry| entry.path())
            .find(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .unwrap_or("")
                    .starts_with("replaced-vault-")
            })
            .expect("safety copy folder must exist");
        assert!(safety.join("secret_key.dpapi").exists());
        assert!(message.contains(&safety.display().to_string()) || message.contains("replaced-vault-"));
        assert_live_intact(live.path(), &created.secret_key, &key_bytes);
    }
}

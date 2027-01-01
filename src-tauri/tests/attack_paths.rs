//! Ways in that were closed after a search for them. Made-up data only.
use std::fs;
use std::sync::Arc;

use ahiram_lib::browser::{Browser, Tell};
use ahiram_lib::models::{Category, ItemPayload, VaultItem};
use ahiram_lib::paths::{emergency_kit_saved_path_file, write_saved_emergency_kit_path};
use ahiram_lib::vault::VaultService;
use parking_lot::Mutex;
use serde_json::{json, Value};

const MASTER: &str = "Copper-Meadow-Lantern-91-TEST";

#[test]
fn chrome_cannot_empty_the_vault() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    vault.create_vault(MASTER).unwrap();
    let ids: Vec<String> = (0..32)
        .map(|n| {
            let payload = ItemPayload { title: format!("Site {n}"), url: format!("https://site{n}.test"), username: "ada".into(), password: "Made-up-One-1!".into(), ..Default::default() };
            vault.save_item(VaultItem { id: String::new(), category: Category::Login, favorite: false, created_at: 0, updated_at: 0, unreadable: false, payload }).unwrap().id
        })
        .collect();
    let vault = Arc::new(Mutex::new(vault));
    let notices = Arc::new(Mutex::new(0));
    let count = notices.clone();
    let browser = Browser::new(vault.clone(), move |tell| {
        if matches!(tell, Tell::Notice(_)) {
            *count.lock() += 1;
        }
    });
    let send = |message: Value| -> Value { serde_json::from_slice(&browser.handle(&serde_json::to_vec(&message).unwrap())).unwrap() };
    let token = send(json!({ "cmd": "pair", "code": browser.start_pairing().unwrap() }))["token"].clone();
    let fill = |n: usize| send(json!({ "cmd": "fill", "item": ids[n], "url": format!("https://site{n}.test"), "token": token }));

    for _ in 0..50 {
        assert_eq!(fill(0)["password"], "Made-up-One-1!", "the same login again is normal use");
    }
    for n in 1..30 {
        assert_eq!(fill(n)["password"], "Made-up-One-1!", "{n}");
    }
    for n in [30, 31, 0] {
        let reply = fill(n);
        assert!(reply["password"].is_null() && reply["error"].as_str().unwrap().contains("Lock Ahiram"), "{n}");
    }
    assert_eq!(*notices.lock(), 1, "the person is told once");

    vault.lock().lock();
    vault.lock().unlock(MASTER, None).unwrap();
    assert_eq!(fill(30)["password"], "Made-up-One-1!", "the Master Password starts it again");
}

#[test]
fn nothing_outside_the_vault_says_where_the_emergency_kit_is() {
    let (dir, other) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    let created = vault.create_vault(MASTER).unwrap();
    let kit = other.path().join("my-own-kit-name.pdf");
    vault.save_emergency_kit(&kit, Some(&created.secret_key), None).unwrap();
    let mentions = || {
        fs::read_dir(dir.path()).unwrap().flatten().filter(|f| f.path().is_file()).any(|f| String::from_utf8_lossy(&fs::read(f.path()).unwrap()).contains("my-own-kit-name"))
    };
    assert!(!mentions());
    assert_eq!(vault.emergency_kit_path(), kit);

    // A vault from an earlier version has it in a file. Unlocking takes it in.
    vault.lock();
    write_saved_emergency_kit_path(dir.path(), &kit).unwrap();
    assert!(mentions());
    assert!(vault.delete_emergency_kit_files().is_err() && kit.exists(), "not while it is locked");
    vault.unlock(MASTER, None).unwrap();
    assert!(!mentions() && !emergency_kit_saved_path_file(dir.path()).exists());
    assert_eq!(vault.emergency_kit_path(), kit);
    vault.delete_emergency_kit_files().unwrap();
    assert!(!kit.exists() && vault.emergency_kit_path().as_os_str().is_empty());
}

#[test]
fn deleting_old_backups_also_deletes_the_vault_copies_a_restore_kept() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    let created = vault.create_vault(MASTER).unwrap();
    let backup = vault.create_backup(None).unwrap();
    let kept = vault.restore_from_backup(backup.path.as_ref(), MASTER, &created.secret_key).unwrap().unwrap();
    assert!(kept.join("vault.db").exists());

    // These are not copies of this vault, so nobody asked to delete them.
    let other = dir.path().join("replaced-vault-5");
    fs::create_dir(&other).unwrap();
    let mut header: Value = serde_json::from_slice(&fs::read(kept.join("vault.header")).unwrap()).unwrap();
    header["vault_id"] = json!("A3-OTHER2");
    fs::write(other.join("vault.header"), header.to_string()).unwrap();
    let mine = dir.path().join("replaced-vault-mine");
    fs::create_dir(&mine).unwrap();
    fs::copy(kept.join("vault.header"), mine.join("vault.header")).unwrap();

    vault.change_master_password(MASTER, "Silver-Harbor-Pencil-47-TEST", None).unwrap();
    vault.refresh_backups_after_password_change().unwrap();
    assert!(!kept.exists(), "it would still open with the old password");
    assert!(other.exists() && mine.exists());
    assert_eq!(vault.list_backups().unwrap().len(), 1);
}

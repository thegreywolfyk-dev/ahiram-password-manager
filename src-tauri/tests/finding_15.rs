//! Finding 15: Argon2id must use at least 64 MiB and 3 iterations, reject
//! out-of-bounds header parameters, and upgrade KDF settings on password change.
//! Made-up passwords only.

use std::fs;
use std::time::Instant;

use strongbox_lib::crypto::KdfParams;
use strongbox_lib::header;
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
            title: "KDF Login".into(),
            username: "kdf-user".into(),
            password: "Made-up-KDF-Password-15!".into(),
            url: "https://kdf.example/login".into(),
            notes: "made-up kdf note".into(),
            ..Default::default()
        },
    }
}

#[test]
fn finding_15_new_vaults_use_at_least_64_mib_and_3_rounds() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::new(dir.path().to_path_buf());
    vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    let header = header::read_header(dir.path()).unwrap();
    assert!(
        header.kdf.memory_kib >= 65_536,
        "new vault KDF memory must be at least 64 MiB, got {}",
        header.kdf.memory_kib
    );
    assert!(
        header.kdf.iterations >= 3,
        "new vault KDF iterations must be at least 3, got {}",
        header.kdf.iterations
    );

    vault.lock();
    let started = Instant::now();
    vault.unlock("Copper-Meadow-Lantern-91-TEST", None).unwrap();
    let elapsed = started.elapsed();
    // Debug test builds are slower than the shipped app. Keep the floor at 64 MiB / 3
    // rounds rather than raising cost further when this measurement is already above 1s.
    println!("PRODUCTION_UNLOCK_MS={}", elapsed.as_millis());
    assert!(
        elapsed.as_secs() < 10,
        "unlock with production Argon2id parameters must still finish promptly, took {elapsed:?}"
    );
}

#[test]
fn finding_15_legacy_kdf_unlocks_and_upgrades_on_password_change() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::new(dir.path().to_path_buf());
    vault.set_kdf_override_for_tests(KdfParams::legacy_minimum());
    let created = vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    vault.save_item(sample_item()).unwrap();
    let before = header::read_header(dir.path()).unwrap();
    assert_eq!(before.kdf.memory_kib, 19_456);
    assert_eq!(before.kdf.iterations, 2);

    vault.lock();
    vault
        .unlock("Copper-Meadow-Lantern-91-TEST", Some(&created.secret_key))
        .expect("legacy 19 MiB / 2-round vault must still unlock");
    vault.clear_kdf_override_for_tests();
    vault
        .change_master_password("Copper-Meadow-Lantern-91-TEST", "MasterPassword-NEW-TEST", Some(&created.secret_key))
        .unwrap();

    let after = header::read_header(dir.path()).unwrap();
    assert!(
        after.kdf.memory_kib >= 65_536 && after.kdf.iterations >= 3,
        "Master Password change must upgrade KDF parameters, got {} KiB / {} rounds",
        after.kdf.memory_kib,
        after.kdf.iterations
    );

    vault.lock();
    vault
        .unlock("MasterPassword-NEW-TEST", Some(&created.secret_key))
        .expect("upgraded vault must unlock with the new Master Password");
    let items = vault.list_items(Some("kdf-user"), None, None, false).unwrap();
    assert_eq!(items.len(), 1);
}

#[test]
fn finding_15_out_of_bounds_header_kdf_params_are_rejected_safely() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    vault.lock();

    let path = header::header_path(dir.path());
    let mut value: serde_json::Value = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    value["kdf"]["memory_kib"] = serde_json::json!(50_000_000u32);
    fs::write(&path, serde_json::to_vec_pretty(&value).unwrap()).unwrap();

    let started = Instant::now();
    let err = vault
        .unlock("Copper-Meadow-Lantern-91-TEST", None)
        .expect_err("a tampered huge KDF memory value must be rejected");
    let elapsed = started.elapsed();
    assert!(
        elapsed.as_secs_f32() < 1.0,
        "rejecting an out-of-bounds header must not allocate the requested memory, took {elapsed:?}"
    );
    let message = err.to_string();
    assert!(
        !message.to_lowercase().contains("masterpassword"),
        "error messages must not include secrets"
    );

    value["kdf"]["memory_kib"] = serde_json::json!(8_192);
    value["kdf"]["iterations"] = serde_json::json!(99);
    fs::write(&path, serde_json::to_vec_pretty(&value).unwrap()).unwrap();
    assert!(vault.unlock("Copper-Meadow-Lantern-91-TEST", None).is_err());
}

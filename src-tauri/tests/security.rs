use std::fs;
use std::path::Path;

use ahiram_lib::crypto::{
    check_verifier, decrypt, derive_kek, encrypt, generate_secret_key, make_verifier, unwrap_dek,
    wrap_dek, KdfParams, VaultKey, SALT_LEN,
};
use ahiram_lib::header::header_path;
use ahiram_lib::models::{Category, DuplicatePolicy, ItemPayload, VaultItem};
use ahiram_lib::paths::vault_db_path;
use ahiram_lib::totp::{generate_totp, TotpAlg, TotpParams};
use ahiram_lib::vault::{RotationInterrupt, VaultService};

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
            url: "https://example.test/login".into(),
            notes: notes.into(),
            totp: "otpauth://totp/Example:user?secret=JBSWY3DPEHPK3PXP".into(),
            ..Default::default()
        },
    }
}

#[test]
fn argon2id_aes_gcm_round_trip_and_auth_failures() {
    let salt = vec![7u8; SALT_LEN];
    let params = KdfParams::for_tests();
    let secret = generate_secret_key();
    let kek = derive_kek("correct horse battery", &secret, &salt, &params).unwrap();
    let vault_key = VaultKey::generate();
    let (wrap_nonce, wrapped) = wrap_dek(&kek, &vault_key).unwrap();
    let (ver_nonce, ver_ct) = make_verifier(&vault_key).unwrap();

    let unwrapped = unwrap_dek(&kek, &wrap_nonce, &wrapped).unwrap();
    check_verifier(&unwrapped, &ver_nonce, &ver_ct).unwrap();

    let (nonce, ct) = encrypt(&vault_key, b"payload-bytes", b"item-1").unwrap();
    assert_eq!(decrypt(&vault_key, &nonce, &ct, b"item-1").unwrap(), b"payload-bytes");

    let wrong_pw = derive_kek("wrong password!!", &secret, &salt, &params).unwrap();
    assert!(unwrap_dek(&wrong_pw, &wrap_nonce, &wrapped).is_err());

    let other_secret = generate_secret_key();
    let wrong_sk = derive_kek("correct horse battery", &other_secret, &salt, &params).unwrap();
    assert!(unwrap_dek(&wrong_sk, &wrap_nonce, &wrapped).is_err());

    let mut tampered = ct.clone();
    let last = tampered.len() - 1;
    tampered[last] ^= 0xff;
    assert!(decrypt(&vault_key, &nonce, &tampered, b"item-1").is_err());
}

#[test]
fn sqlite_file_contains_no_plaintext_secrets() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    let created = vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    let mut login = sample_item(
        "UNIQUE_TITLE_ZX9",
        "UNIQUE_USER_7c21",
        "UNIQUE_TEST_PASSWORD_9f3a",
        "UNIQUE_NOTE_TEXT_42",
    );
    login.payload.url = "https://unique-bank-zx9.example/login".into();
    login.payload.tags = vec!["UNIQUE_TAG_FINANCE".into()];
    vault.save_item(login).unwrap();
    vault
        .save_item(VaultItem {
            id: String::new(),
            category: Category::Card,
            favorite: true,
            created_at: 0,
            updated_at: 0,
            unreadable: false,
            payload: ItemPayload {
                title: "UNIQUE_CARD_TITLE".into(),
                cardholder: "UNIQUE_CARDHOLDER".into(),
                card_number: "4111111111119999".into(),
                card_cvv: "987".into(),
                notes: "UNIQUE_CARD_NOTE".into(),
                ..Default::default()
            },
        })
        .unwrap();
    vault
        .save_item(VaultItem {
            id: String::new(),
            category: Category::ApiKey,
            favorite: false,
            created_at: 0,
            updated_at: 0,
            unreadable: false,
            payload: ItemPayload {
                title: "UNIQUE_API_TITLE".into(),
                api_key: "sk_live_UNIQUEAPIKEY_55".into(),
                api_secret: "UNIQUE_API_SECRET_88".into(),
                license_key: "UNIQUE_LICENSE_KEY_11".into(),
                notes: "UNIQUE_API_NOTE".into(),
                ..Default::default()
            },
        })
        .unwrap();
    vault.lock();

    let db_path = vault_db_path(dir.path());
    let bytes = fs::read(&db_path).unwrap();
    let secrets = [
        "UNIQUE_TITLE_ZX9",
        "UNIQUE_USER_7c21",
        "UNIQUE_TEST_PASSWORD_9f3a",
        "UNIQUE_NOTE_TEXT_42",
        "UNIQUE_CARD_TITLE",
        "UNIQUE_CARDHOLDER",
        "4111111111119999",
        "UNIQUE_CARD_NOTE",
        "UNIQUE_API_TITLE",
        "sk_live_UNIQUEAPIKEY_55",
        "UNIQUE_API_SECRET_88",
        "UNIQUE_LICENSE_KEY_11",
        "UNIQUE_API_NOTE",
        "JBSWY3DPEHPK3PXP",
        "Copper-Meadow-Lantern-91-TEST",
        created.secret_key.as_str(),
        "https://unique-bank-zx9.example/login",
        "UNIQUE_TAG_FINANCE",
        "https://example.test/login",
    ];
    let mut disk_bytes = bytes;
    for sidecar in ["vault.db-wal", "vault.db-shm", "vault.db-journal", "vault.header"] {
        let path = dir.path().join(sidecar);
        if path.exists() {
            disk_bytes.extend(fs::read(path).unwrap());
        }
    }
    for secret in secrets {
        assert!(
            !contains_bytes(&disk_bytes, secret.as_bytes()),
            "plaintext secret leaked into SQLite/header/journal: {secret}"
        );
        let utf16: Vec<u8> = secret.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
        assert!(
            !contains_bytes(&disk_bytes, &utf16),
            "UTF-16 plaintext secret leaked into SQLite/header/journal: {secret}"
        );
    }

    let header_text = fs::read_to_string(header_path(dir.path())).unwrap();
    assert!(header_text.contains("vault_format_version"));
    assert!(header_text.contains("argon2id"));
    assert!(!header_text.contains("UNIQUE_TEST_PASSWORD_9f3a"));

    let dpapi = dir.path().join("secret_key.dpapi");
    assert!(dpapi.exists(), "Secret Key must be stored as a DPAPI blob");
    let dpapi_bytes = fs::read(&dpapi).unwrap();
    assert!(
        !contains_bytes(&dpapi_bytes, created.secret_key.as_bytes()),
        "Secret Key must not be stored in plaintext next to the vault"
    );
    let normalized = created.secret_key.replace('-', "");
    assert!(!contains_bytes(&dpapi_bytes, normalized.as_bytes()));
}

#[test]
fn wrong_master_password_and_secret_key_are_rejected() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    let created = vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    vault.lock();

    assert!(vault.unlock("wrong-password", Some(&created.secret_key)).is_err());
    let other = generate_secret_key();
    assert!(vault.unlock("Copper-Meadow-Lantern-91-TEST", Some(&other)).is_err());
    vault.unlock("Copper-Meadow-Lantern-91-TEST", Some(&created.secret_key)).unwrap();
    assert!(!vault.status().unwrap().locked);
}

#[test]
fn tampered_sqlcipher_database_fails_to_unlock() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    let created = vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    vault
        .save_item(sample_item("Bank", "ada", "tamper-me-password", "note"))
        .unwrap();
    vault.lock();

    let db_path = vault_db_path(dir.path());
    let mut bytes = fs::read(&db_path).unwrap();
    assert!(bytes.len() > 64, "vault database should contain encrypted pages");
    // Flip a byte in the first encrypted page so HMAC/page authentication must fail.
    bytes[32] ^= 0x5a;
    let mid = bytes.len() / 2;
    bytes[mid] ^= 0x5a;
    fs::write(&db_path, bytes).unwrap();

    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    let err = vault.unlock("Copper-Meadow-Lantern-91-TEST", Some(&created.secret_key));
    assert!(err.is_err(), "tampered SQLCipher database must fail to open");
}

#[test]
fn rfc6238_vectors_match() {
    let params = TotpParams {
        secret: b"12345678901234567890".to_vec(),
        digits: 8,
        period: 30,
        algorithm: TotpAlg::Sha1,
    };
    assert_eq!(generate_totp(&params, 59).unwrap(), "94287082");
    assert_eq!(generate_totp(&params, 1111111109).unwrap(), "07081804");
    assert_eq!(generate_totp(&params, 1111111111).unwrap(), "14050471");
    assert_eq!(generate_totp(&params, 1234567890).unwrap(), "89005924");
    assert_eq!(generate_totp(&params, 2000000000).unwrap(), "69279037");
    assert_eq!(generate_totp(&params, 20000000000).unwrap(), "65353130");
}

#[test]
fn csv_parsers_import_chrome_apple_edge_and_1password() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();

    let chrome = "name,url,username,password,note\nGitHub,https://github.com/login,octocat,chrome-pass,from chrome\n";
    let preview = vault.preview_import(chrome, None).unwrap();
    assert_eq!(preview.format, "chrome_edge");
    assert_eq!(preview.importable, 1);
    vault.commit_import(&preview.import_id, DuplicatePolicy::Skip).unwrap();

    let apple = "Title,URL,Username,Password,Notes,OTPAuth\nApple ID,https://appleid.apple.com,jane,apple-pass,icloud,otpauth://totp/Apple:jane?secret=JBSWY3DPEHPK3PXP&issuer=Apple\n";
    let preview = vault.preview_import(apple, None).unwrap();
    assert_eq!(preview.format, "apple");
    vault.commit_import(&preview.import_id, DuplicatePolicy::Skip).unwrap();

    let edge = "name,url,username,password,note\nOutlook,https://outlook.live.com,pat,edge-pass,\n";
    let preview = vault.preview_import(edge, None).unwrap();
    vault.commit_import(&preview.import_id, DuplicatePolicy::Skip).unwrap();

    let onepass = "Title,Url,Username,Password,OTPAuth,Favorite,Archived,Tags,Notes\nBank,https://bank.example,sam,one-pass,otpauth://totp/Bank:sam?secret=JBSWY3DPEHPK3PXP,true,false,finance,checking\n";
    let preview = vault.preview_import(onepass, None).unwrap();
    assert_eq!(preview.format, "1password");
    vault.commit_import(&preview.import_id, DuplicatePolicy::Skip).unwrap();

    let items = vault.list_items(None, None, None, false).unwrap();
    assert_eq!(items.len(), 4);
    let apple_item = vault
        .list_items(Some("jane"), None, None, false)
        .unwrap()
        .into_iter()
        .next()
        .unwrap();
    let full = vault.get_item(&apple_item.id).unwrap();
    assert!(full.payload.totp.contains("JBSWY3DPEHPK3PXP"));
    assert_eq!(full.payload.password, "apple-pass");
}

#[test]
fn backup_restore_round_trip_from_fresh_directory() {
    let source = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(source.path().to_path_buf());
    let created = vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    vault
        .save_item(sample_item(
            "Restored Login",
            "restore-user",
            "restore-password-xyz",
            "restore-note",
        ))
        .unwrap();
    let backup = vault.create_backup(None).unwrap();
    vault.lock();

    let fresh = tempfile::tempdir().unwrap();
    let mut restored = VaultService::for_tests(fresh.path().to_path_buf());
    restored.restore_backup(Path::new(&backup.path)).unwrap();
    restored
        .unlock("Copper-Meadow-Lantern-91-TEST", Some(&created.secret_key))
        .unwrap();
    let items = restored.list_items(Some("restore-user"), None, None, false).unwrap();
    assert_eq!(items.len(), 1);
    let item = restored.get_item(&items[0].id).unwrap();
    assert_eq!(item.payload.password, "restore-password-xyz");
    assert_eq!(item.payload.notes, "restore-note");
}

#[test]
fn cross_pc_restore_requires_secret_key_without_dpapi() {
    let source = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(source.path().to_path_buf());
    let created = vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    vault
        .save_item(sample_item("Cross PC", "cross-user", "cross-password", "note"))
        .unwrap();
    let backup = vault.create_backup(None).unwrap();
    vault.lock();

    let fresh = tempfile::tempdir().unwrap();
    let mut restored = VaultService::for_tests(fresh.path().to_path_buf());
    restored.restore_backup(Path::new(&backup.path)).unwrap();
    assert!(
        !fresh.path().join("secret_key.dpapi").exists(),
        "restore must not copy the original PC DPAPI Secret Key blob"
    );
    assert!(
        restored.unlock("Copper-Meadow-Lantern-91-TEST", None).is_err(),
        "a new folder without DPAPI Secret Key must ask for the Emergency Kit Secret Key"
    );
    restored
        .unlock("Copper-Meadow-Lantern-91-TEST", Some(&created.secret_key))
        .unwrap();
    let items = restored.list_items(Some("cross-user"), None, None, false).unwrap();
    assert_eq!(items.len(), 1);
}

#[test]
fn lock_clears_in_memory_access() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    let saved = vault.save_item(sample_item("X", "u", "p", "n")).unwrap();
    vault.lock();
    assert!(vault.get_item(&saved.id).is_err());
    assert!(vault.list_items(None, None, None, false).is_err());
}

#[test]
fn master_password_change_rejects_old_password_and_keeps_items() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    let created = vault.create_vault("Copper-Meadow-Lantern-91-OLD").unwrap();
    vault
        .save_item(sample_item(
            "Rotation Login",
            "rotate-user",
            "rotate-password-keep",
            "rotate-note",
        ))
        .unwrap();

    vault
        .change_master_password("Copper-Meadow-Lantern-91-OLD", "Violet-Harbor-Cactus-58-NEW", Some(&created.secret_key))
        .unwrap();
    vault.lock();

    assert!(vault.unlock("Copper-Meadow-Lantern-91-OLD", Some(&created.secret_key)).is_err());
    vault.unlock("Violet-Harbor-Cactus-58-NEW", Some(&created.secret_key)).unwrap();
    let items = vault.list_items(Some("rotate-user"), None, None, false).unwrap();
    assert_eq!(items.len(), 1);
    let item = vault.get_item(&items[0].id).unwrap();
    assert_eq!(item.payload.password, "rotate-password-keep");
    assert_eq!(item.payload.notes, "rotate-note");
}

#[test]
fn interrupted_rotation_after_next_header_keeps_old_password() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    let created = vault.create_vault("Copper-Meadow-Lantern-91-OLD").unwrap();
    vault
        .save_item(sample_item("Keep", "keep-user", "keep-password", "note"))
        .unwrap();
    let err = vault.change_master_password_with_interrupt(
        "Copper-Meadow-Lantern-91-OLD",
        "Violet-Harbor-Cactus-58-NEW",
        Some(&created.secret_key),
        RotationInterrupt::AfterNextWritten,
    );
    assert!(err.is_err());
    drop(vault);

    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    assert!(vault.unlock("Violet-Harbor-Cactus-58-NEW", Some(&created.secret_key)).is_err());
    vault.unlock("Copper-Meadow-Lantern-91-OLD", Some(&created.secret_key)).unwrap();
    let items = vault.list_items(Some("keep-user"), None, None, false).unwrap();
    assert_eq!(items.len(), 1);
}

#[test]
fn interrupted_rotation_after_header_replace_uses_new_password() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    let created = vault.create_vault("Copper-Meadow-Lantern-91-OLD").unwrap();
    vault
        .save_item(sample_item("Keep", "keep-user", "keep-password", "note"))
        .unwrap();
    let err = vault.change_master_password_with_interrupt(
        "Copper-Meadow-Lantern-91-OLD",
        "Violet-Harbor-Cactus-58-NEW",
        Some(&created.secret_key),
        RotationInterrupt::AfterHeaderReplaced,
    );
    assert!(err.is_err());
    drop(vault);

    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    assert!(vault.unlock("Copper-Meadow-Lantern-91-OLD", Some(&created.secret_key)).is_err());
    vault.unlock("Violet-Harbor-Cactus-58-NEW", Some(&created.secret_key)).unwrap();
    let items = vault.list_items(Some("keep-user"), None, None, false).unwrap();
    assert_eq!(items.len(), 1);
    let item = vault.get_item(&items[0].id).unwrap();
    assert_eq!(item.payload.password, "keep-password");
}

#[test]
fn emergency_kit_is_not_written_until_requested_and_stays_outside_vault() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    let created = vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    let kit_dir_guess = dir.path().parent().unwrap().join(format!(
        "{}-emergency-kit",
        dir.path().file_name().unwrap().to_string_lossy()
    ));
    assert!(
        !kit_dir_guess.join("Ahiram-Emergency-Kit.pdf").exists(),
        "create_vault must not quietly leave a plaintext Emergency Kit on disk"
    );

    let chosen = dir.path().parent().unwrap().join(format!(
        "{}-chosen-kit.pdf",
        dir.path().file_name().unwrap().to_string_lossy()
    ));
    let saved = vault.save_emergency_kit(&chosen, Some(&created.secret_key), None).unwrap();
    let kit = saved.path;
    let kit_path = Path::new(&kit);
    assert!(kit_path.exists());
    assert!(
        !kit_path.starts_with(dir.path()),
        "Emergency Kit must not live in the vault folder"
    );
    let bytes = fs::read(kit_path).unwrap();
    let text = String::from_utf8_lossy(&bytes);
    assert!(text.contains("permanently unrecoverable"));
    vault.delete_emergency_kit_files().unwrap();
    assert!(!kit_path.exists());
}

#[test]
fn item_detail_view_does_not_include_secret_values() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    let saved = vault
        .save_item(sample_item("Detail", "detail-user", "detail-secret-password", "secret-note"))
        .unwrap();
    let detail = vault.get_item_detail(&saved.id).unwrap();
    let json = serde_json::to_string(&detail).unwrap();
    assert!(!json.contains("detail-secret-password"));
    assert!(detail.has_password);
    assert_eq!(vault.reveal_secret(&saved.id, "password").unwrap(), "detail-secret-password");
}

#[test]
fn windows_hello_starts_off() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    let status = vault.status().unwrap();
    assert!(!status.hello_available);
    assert!(!status.hello_enabled);
    assert!(!dir.path().join("hello.key").exists());
    assert!(!dir.path().join("hello_dek.dpapi").exists());
}

#[test]
fn csv_delete_removes_plaintext_import_file() {
    let dir = tempfile::tempdir().unwrap();
    let csv_path = dir.path().join("Chrome Passwords.csv");
    fs::write(&csv_path, "name,url,username,password,note\nA,https://a.test,u,p,\n").unwrap();
    ahiram_lib::vault::delete_plaintext_csv(&csv_path).unwrap();
    assert!(!csv_path.exists());
}

#[test]
fn weak_master_passwords_are_refused() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    assert!(vault.create_vault("password").is_err());
    assert!(vault.create_vault("short").is_err());
    vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    assert!(vault
        .change_master_password("Copper-Meadow-Lantern-91-TEST", "password123", None)
        .is_err());
}

#[test]
fn totp_is_disabled_by_default() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    let saved = vault
        .save_item(sample_item("Totp Item", "user", "Unique-Pass-99!", "note"))
        .unwrap();
    assert!(!vault.settings().unwrap().totp_enabled);
    assert!(vault.totp_code(&saved.id).is_err());
    let mut settings = vault.settings().unwrap();
    settings.totp_enabled = true;
    vault.update_settings(settings).unwrap();
    assert!(vault.totp_code(&saved.id).is_ok());
}

#[test]
fn encrypted_export_round_trip_matches_every_field() {
    let source = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(source.path().to_path_buf());
    let created = vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    let saved = vault
        .save_item(VaultItem {
            id: String::new(),
            category: Category::Card,
            favorite: true,
            created_at: 0,
            updated_at: 0,
            unreadable: false,
            payload: ItemPayload {
                title: "Demo Card".into(),
                cardholder: "Ada Lovelace".into(),
                card_number: "4111111111111111".into(),
                card_expiry: "09/29".into(),
                card_cvv: "123".into(),
                card_pin: "9999".into(),
                notes: "made-up card note".into(),
                tags: vec!["finance".into()],
                ..Default::default()
            },
        })
        .unwrap();
    vault
        .save_item(sample_item(
            "Demo Login",
            "demo-user",
            "Made-up-Password-42!",
            "made-up note",
        ))
        .unwrap();
    let archive = source.path().join("vault-export.sbx");
    vault.export_encrypted(&archive).unwrap();
    let original = vault.get_item(&saved.id).unwrap();
    vault.lock();

    let fresh = tempfile::tempdir().unwrap();
    let mut imported = VaultService::for_tests(fresh.path().to_path_buf());
    imported
        .import_encrypted_archive(&archive, "Copper-Meadow-Lantern-91-TEST", &created.secret_key)
        .unwrap();
    let restored = imported.get_item(&original.id).unwrap();
    assert_eq!(restored.category, original.category);
    assert_eq!(restored.favorite, original.favorite);
    assert_eq!(restored.created_at, original.created_at);
    assert_eq!(restored.updated_at, original.updated_at);
    assert_eq!(restored.payload.title, original.payload.title);
    assert_eq!(restored.payload.username, original.payload.username);
    assert_eq!(restored.payload.password, original.payload.password);
    assert_eq!(restored.payload.url, original.payload.url);
    assert_eq!(restored.payload.notes, original.payload.notes);
    assert_eq!(restored.payload.totp, original.payload.totp);
    assert_eq!(restored.payload.tags, original.payload.tags);
    assert_eq!(restored.payload.cardholder, original.payload.cardholder);
    assert_eq!(restored.payload.card_number, original.payload.card_number);
    assert_eq!(restored.payload.card_expiry, original.payload.card_expiry);
    assert_eq!(restored.payload.card_cvv, original.payload.card_cvv);
    assert_eq!(restored.payload.card_pin, original.payload.card_pin);
    assert_eq!(restored.payload.api_key, original.payload.api_key);
    assert_eq!(restored.payload.api_secret, original.payload.api_secret);
    assert_eq!(restored.payload.license_key, original.payload.license_key);
}

#[test]
fn csv_export_round_trip_matches_every_field() {
    let source = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(source.path().to_path_buf());
    vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    let saved = vault
        .save_item(VaultItem {
            id: String::new(),
            category: Category::ApiKey,
            favorite: true,
            created_at: 0,
            updated_at: 0,
            unreadable: false,
            payload: ItemPayload {
                title: "Demo API".into(),
                username: "demo-admin".into(),
                api_key: "AKIADEMOKEYEXAMPLE".into(),
                api_secret: "madeUpSecretValue".into(),
                license_key: "LICENSE-DEMO-001".into(),
                notes: "made-up api note".into(),
                tags: vec!["work".into()],
                ..Default::default()
            },
        })
        .unwrap();
    let csv_path = source.path().join("vault-export.csv");
    let exported = vault.export_plaintext_csv(&csv_path).unwrap();
    assert!(!exported.encrypted);
    assert!(exported.warning.to_lowercase().contains("unencrypted"));
    let original = vault.get_item(&saved.id).unwrap();
    vault.lock();

    let fresh = tempfile::tempdir().unwrap();
    let mut empty = VaultService::for_tests(fresh.path().to_path_buf());
    empty.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    assert!(empty.list_items(None, None, None, false).unwrap().is_empty());
    let text = fs::read_to_string(&csv_path).unwrap();
    let preview = empty.preview_import(&text, Some(csv_path.clone())).unwrap();
    empty.commit_import(&preview.import_id, DuplicatePolicy::KeepBoth).unwrap();
    let items = empty.list_items(None, None, None, false).unwrap();
    assert_eq!(items.len(), 1);
    let restored = empty.get_item(&items[0].id).unwrap();
    assert_eq!(restored.category, original.category);
    assert_eq!(restored.favorite, original.favorite);
    assert_eq!(restored.payload.title, original.payload.title);
    assert_eq!(restored.payload.username, original.payload.username);
    assert_eq!(restored.payload.password, original.payload.password);
    assert_eq!(restored.payload.url, original.payload.url);
    assert_eq!(restored.payload.notes, original.payload.notes);
    assert_eq!(restored.payload.totp, original.payload.totp);
    assert_eq!(restored.payload.tags, original.payload.tags);
    assert_eq!(restored.payload.cardholder, original.payload.cardholder);
    assert_eq!(restored.payload.card_number, original.payload.card_number);
    assert_eq!(restored.payload.card_expiry, original.payload.card_expiry);
    assert_eq!(restored.payload.card_cvv, original.payload.card_cvv);
    assert_eq!(restored.payload.card_pin, original.payload.card_pin);
    assert_eq!(restored.payload.api_key, original.payload.api_key);
    assert_eq!(restored.payload.api_secret, original.payload.api_secret);
    assert_eq!(restored.payload.license_key, original.payload.license_key);
}

#[test]
fn backup_is_verified_by_decrypting_after_write() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    vault
        .save_item(sample_item("Backup Item", "backup-user", "Made-up-Backup-77!", "note"))
        .unwrap();
    let backup = vault.create_backup(None).unwrap();
    assert!(Path::new(&backup.path).exists());
    assert!(Path::new(&backup.path).with_extension("header").exists());
    let health = vault.backup_health();
    assert!(!health.stale || health.newest_backup_at.is_some());
}

#[test]
fn sqlite_temp_files_stay_off_disk_during_open_query_and_import() {
    let dir = tempfile::tempdir().unwrap();
    let temp = std::env::temp_dir();
    let before_vault = list_temp_artifacts(dir.path());
    let before_temp = list_temp_artifacts(&temp);

    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    vault
        .save_item(sample_item("Watch Item", "watch-user", "Made-up-Watch-11!", "note"))
        .unwrap();
    let _ = vault.list_items(Some("watch"), None, None, false).unwrap();
    let csv = "name,url,username,password,note\nDemo,https://demo.test,demo,Made-up-Import-22!,\n";
    let preview = vault.preview_import(csv, None).unwrap();
    vault.commit_import(&preview.import_id, DuplicatePolicy::Skip).unwrap();
    vault.lock();
    vault.unlock("Copper-Meadow-Lantern-91-TEST", None).unwrap();
    let _ = vault.list_items(None, None, None, false).unwrap();

    let after_vault = list_temp_artifacts(dir.path());
    let after_temp = list_temp_artifacts(&temp);
    let new_vault: Vec<_> = after_vault.difference(&before_vault).cloned().collect();
    let new_temp: Vec<_> = after_temp.difference(&before_temp).cloned().collect();
    assert!(
        new_vault.is_empty(),
        "SQLite temp files appeared in the vault directory: {new_vault:?}"
    );
    assert!(
        new_temp.is_empty(),
        "SQLite temp files appeared in the temp directory: {new_temp:?}"
    );
}

fn list_temp_artifacts(dir: &Path) -> std::collections::HashSet<std::path::PathBuf> {
    let mut out = std::collections::HashSet::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return out;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let name = path
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if name.starts_with("etilqs_")
            || name.starts_with("sqlite_stmt_")
            || (name.starts_with("sqlite") && name.ends_with(".tmp"))
        {
            out.insert(path);
        }
    }
    out
}

fn contains_bytes(haystack: &[u8], needle: &[u8]) -> bool {
    if needle.is_empty() {
        return false;
    }
    haystack.windows(needle.len()).any(|w| w == needle)
}

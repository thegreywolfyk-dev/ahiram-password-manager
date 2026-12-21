//! RECHECK-4 items 7, 8 and 9. Made-up data only.

use std::fs;

use strongbox_lib::generator::generate_diceware;
use strongbox_lib::password_strength::evaluate;
use strongbox_lib::vault::VaultService;

const PASSWORD: &str = "Violet-Harbor-Cactus-58-TEST";

#[test]
fn item_7_master_password_needs_the_top_score_and_twelve_characters() {
    // Random, but short.
    let short = evaluate("k9#mQ2!vL8p");
    assert!(!short.accepted);
    assert!(short.message.contains("12 characters"), "{}", short.message);
    for weak in ["Password1234", "Summer2026!!", "ILoveMyDog123", "qwertyuiop12", "LetMeIn-Please"] {
        let result = evaluate(weak);
        assert!(!result.accepted, "{weak} scored {}", result.score);
    }
    assert!(evaluate(PASSWORD).accepted);
    for _ in 0..200 {
        let phrase = generate_diceware().unwrap();
        assert!(evaluate(&phrase).accepted, "the app's own passphrase was refused: {phrase}");
    }
}

#[test]
fn item_8_saving_the_kit_needs_the_password_or_the_key_just_shown() {
    let dir = tempfile::tempdir().unwrap();
    let out = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    let created = vault.create_vault(PASSWORD).unwrap();
    let other = strongbox_lib::crypto::generate_secret_key();
    let kit = out.path().join("kit.pdf");

    assert!(vault.save_emergency_kit(&kit, None, None).is_err());
    assert!(vault.save_emergency_kit(&kit, Some(""), None).is_err());
    assert!(vault.save_emergency_kit(&kit, Some(&other), None).is_err());
    assert!(vault.save_emergency_kit(&kit, Some(&created.secret_key), Some("wrong")).is_err());
    assert!(!kit.exists(), "nothing may be written without proof");

    vault.save_emergency_kit(&kit, Some(&created.secret_key), None).unwrap();
    vault.save_emergency_kit(&kit, None, Some(PASSWORD)).unwrap();
    assert!(kit.exists());
}

#[test]
fn item_9_an_unreadable_restore_marker_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    vault.create_vault(PASSWORD).unwrap();
    drop(vault);
    fs::write(dir.path().join("restore-in-progress.json"), b"{\"safety_co").unwrap();

    let restarted = VaultService::for_tests(dir.path().to_path_buf());
    let notice = restarted.status().unwrap().restore_recovery_notice.expect("the user must be told");
    assert!(notice.contains("cannot be read"), "{notice}");
}

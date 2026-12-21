//! Finding 13: weak Master Passwords must be refused by zxcvbn, including
//! passwords the old length/class rules accepted. Made-up passwords only.

use strongbox_lib::password_strength::{evaluate, require_strong};
use strongbox_lib::vault::VaultService;

const WEAK: [&str; 3] = [
    "Password1234",
    "aaaaaaaaaaaaaaaa",
    "aaa aaa aaa aaa aaa aaa",
];

#[test]
fn finding_13_weak_master_passwords_are_refused_and_never_rated_strong() {
    for password in WEAK {
        let result = evaluate(password);
        assert!(
            !result.accepted,
            "weak Master Password must be refused, got label {} score {}",
            result.label,
            result.score
        );
        assert!(
            result.label != "Strong" && result.label != "Excellent",
            "weak Master Password must not be rated Strong or Excellent, got {}",
            result.label
        );
        assert!(require_strong(password).is_err());
    }

    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    for password in WEAK {
        assert!(
            vault.create_vault(password).is_err(),
            "create_vault must refuse a weak Master Password"
        );
    }
}

#[test]
fn finding_13_strong_password_and_six_word_passphrase_are_accepted() {
    let strong = "k9#mQ2!vL8pR4wXz7nT";
    let passphrase = "abacus-abdomen-abdominal-abide-abiding-ability";

    for password in [strong, passphrase] {
        let result = evaluate(password);
        assert!(result.accepted, "a genuinely strong Master Password must pass");
        assert!(
            result.label == "Strong" || result.label == "Excellent",
            "accepted Master Password should rate Strong or Excellent, got {}",
            result.label
        );
        require_strong(password).unwrap();
    }

    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    vault
        .create_vault(strong)
        .expect("a genuinely strong Master Password must create a vault");
    vault.lock();
    vault.unlock(strong, None).unwrap();

    let dir2 = tempfile::tempdir().unwrap();
    let mut vault2 = VaultService::for_tests(dir2.path().to_path_buf());
    vault2
        .create_vault(passphrase)
        .expect("a 6-word passphrase must create a vault");
}

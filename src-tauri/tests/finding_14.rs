//! Finding 14: passphrases must come from the EFF long wordlist (7,776 words).
//! Made-up data only.

use std::collections::HashSet;

use strongbox_lib::generator::{generate, generate_diceware};
use strongbox_lib::models::GeneratorOptions;
use strongbox_lib::password_strength::evaluate;
use strongbox_lib::vault::VaultService;
use strongbox_lib::wordlist::WORDS;

#[test]
fn finding_14_wordlist_has_7776_unique_eff_words() {
    assert_eq!(WORDS.len(), 7776, "EFF long wordlist must contain 7,776 words");
    let unique: HashSet<&str> = WORDS.iter().copied().collect();
    assert_eq!(unique.len(), 7776, "EFF long wordlist words must be unique");
    assert!(WORDS.contains(&"abacus"));
    assert!(WORDS.contains(&"zoom"));
}

#[test]
fn finding_14_generated_six_word_passphrases_use_eff_words_and_pass_strength() {
    let allowed: HashSet<&str> = WORDS.iter().copied().collect();
    for _ in 0..12 {
        // A few words in the list have a hyphen themselves, such as yo-yo, so count them with spaces between.
        let spaced = generate(&GeneratorOptions { passphrase: true, word_count: 6, separator: " ".into(), ..Default::default() }).unwrap();
        let words: Vec<&str> = spaced.split(' ').collect();
        assert_eq!(words.len(), 6, "generated passphrase must have 6 words");
        for word in &words {
            assert!(
                allowed.contains(word),
                "generated word must come from the EFF long list"
            );
        }
        let phrase = generate_diceware().expect("generate 6-word passphrase");
        let strength = evaluate(&phrase);
        assert!(
            strength.accepted,
            "generated 6-word EFF passphrase must pass Master Password checks, got {} / {}",
            strength.label, strength.score
        );
    }

    let phrase = generate_diceware().unwrap();
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    vault
        .create_vault(&phrase)
        .expect("a generated 6-word EFF passphrase must create a vault");
}

use rand::Rng;

use crate::error::{AppError, AppResult};
use crate::models::GeneratorOptions;

const UPPER: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ";
const LOWER: &[u8] = b"abcdefghijkmnopqrstuvwxyz";
const NUMBERS: &[u8] = b"23456789";
const SYMBOLS: &[u8] = b"!@#$%^&*()-_=+[]{};:,.?";

use crate::wordlist::WORDS;

pub fn generate(options: &GeneratorOptions) -> AppResult<String> {
    if options.passphrase {
        generate_passphrase(options)
    } else {
        generate_password(options)
    }
}

pub fn generate_diceware() -> AppResult<String> {
    generate_passphrase(&GeneratorOptions {
        passphrase: true,
        word_count: 6,
        separator: "-".into(),
        ..GeneratorOptions::default()
    })
}

fn generate_password(options: &GeneratorOptions) -> AppResult<String> {
    let length = options.length.clamp(8, 128) as usize;
    let mut alphabet = Vec::new();
    let mut required = Vec::new();
    if options.uppercase {
        alphabet.extend_from_slice(UPPER);
        required.push(UPPER);
    }
    if options.lowercase {
        alphabet.extend_from_slice(LOWER);
        required.push(LOWER);
    }
    if options.numbers {
        alphabet.extend_from_slice(NUMBERS);
        required.push(NUMBERS);
    }
    if options.symbols {
        alphabet.extend_from_slice(SYMBOLS);
        required.push(SYMBOLS);
    }
    if alphabet.is_empty() {
        return Err(AppError::msg("Select at least one character set"));
    }
    let mut rng = rand::thread_rng();
    let mut chars: Vec<u8> = (0..length).map(|_| alphabet[rng.gen_range(0..alphabet.len())]).collect();
    for (i, set) in required.iter().enumerate() {
        if i < chars.len() {
            chars[i] = set[rng.gen_range(0..set.len())];
        }
    }
    // Fisher-Yates shuffle
    for i in (1..chars.len()).rev() {
        let j = rng.gen_range(0..=i);
        chars.swap(i, j);
    }
    Ok(String::from_utf8(chars).unwrap())
}

fn generate_passphrase(options: &GeneratorOptions) -> AppResult<String> {
    let count = options.word_count.clamp(3, 12) as usize;
    let sep = if options.separator.is_empty() { "-" } else { &options.separator };
    let mut rng = rand::thread_rng();
    let words: Vec<&str> = (0..count).map(|_| WORDS[rng.gen_range(0..WORDS.len())]).collect();
    Ok(words.join(sep))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn password_respects_length_and_classes() {
        let pw = generate(&GeneratorOptions::default()).unwrap();
        assert_eq!(pw.len(), 20);
        assert!(pw.chars().any(|c| c.is_ascii_uppercase()));
        assert!(pw.chars().any(|c| c.is_ascii_lowercase()));
        assert!(pw.chars().any(|c| c.is_ascii_digit()));
    }

    #[test]
    fn passphrase_has_requested_word_count() {
        let mut opts = GeneratorOptions::default();
        opts.passphrase = true;
        opts.word_count = 6;
        let phrase = generate(&opts).unwrap();
        assert_eq!(phrase.split('-').count(), 6);
    }
}

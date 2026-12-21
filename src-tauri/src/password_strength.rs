use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PasswordStrength {
    pub score: u8,
    pub label: String,
    pub accepted: bool,
    pub message: String,
}

const COMMON: &[&str] = &[
    "password", "password1", "password123", "12345678", "123456789", "1234567890",
    "qwerty", "qwertyuiop", "letmein", "welcome", "admin", "iloveyou", "monkey",
    "dragon", "football", "abc123", "11111111", "00000000", "masterpassword",
    "changeme", "secret", "passw0rd",
];

pub fn evaluate(password: &str) -> PasswordStrength {
    let trimmed = password.trim();
    let len = trimmed.chars().count();
    let lower = trimmed.to_ascii_lowercase();
    let words: Vec<&str> = trimmed
        .split(|c: char| c.is_whitespace() || c == '-' || c == '_')
        .filter(|w| w.chars().count() >= 3)
        .collect();
    let classes = [
        trimmed.chars().any(|c| c.is_ascii_lowercase()),
        trimmed.chars().any(|c| c.is_ascii_uppercase()),
        trimmed.chars().any(|c| c.is_ascii_digit()),
        trimmed.chars().any(|c| !c.is_ascii_alphanumeric()),
    ]
    .into_iter()
    .filter(|v| *v)
    .count();

    let common = COMMON.iter().any(|c| lower == *c || lower.replace(['-', '_', ' '], "") == *c);
    let passphrase = words.len() >= 6 && len >= 20;
    let mut score = 0u8;
    if len >= 8 {
        score += 1;
    }
    if len >= 12 {
        score += 1;
    }
    if len >= 16 || passphrase {
        score += 1;
    }
    if classes >= 3 || passphrase {
        score += 1;
    }
    if common || len < 8 {
        score = 0;
    }

    let accepted = !common && (passphrase || (len >= 12 && classes >= 2) || (len >= 16 && classes >= 1));
    let label = match score {
        0 => "Very weak",
        1 => "Weak",
        2 => "Fair",
        3 => "Strong",
        _ => "Excellent",
    };
    let message = if accepted {
        "This Master Password meets Strongbox requirements.".into()
    } else if common {
        "That Master Password is too common. Use a longer unique password or a 6-word passphrase.".into()
    } else {
        "Use at least 12 characters with mixed character types, or a 6-word diceware passphrase.".into()
    };

    PasswordStrength {
        score,
        label: label.into(),
        accepted,
        message,
    }
}

pub fn require_strong(password: &str) -> AppResult<()> {
    let result = evaluate(password);
    if result.accepted {
        Ok(())
    } else {
        Err(AppError::msg(result.message))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn refuses_common_and_short_passwords() {
        assert!(!evaluate("password").accepted);
        assert!(!evaluate("short").accepted);
        assert!(!evaluate("123456789012").accepted);
    }

    #[test]
    fn accepts_long_mixed_or_six_word_passphrase() {
        assert!(evaluate("MasterPassword-TEST").accepted);
        assert!(evaluate("amber-anchor-apple-april-arbor-arrow").accepted);
    }
}

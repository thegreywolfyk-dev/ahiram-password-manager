use serde::{Deserialize, Serialize};
use zxcvbn::zxcvbn;

use crate::error::{AppError, AppResult};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PasswordStrength {
    pub score: u8,
    pub label: String,
    pub accepted: bool,
    pub message: String,
}

/// This one password protects every other, so ask for the top zxcvbn score and a minimum length.
const MIN_ACCEPT_SCORE: u8 = 4;
const MIN_LENGTH: usize = 12;

/// zxcvbn can overrate a repeated token such as `aaa aaa aaa aaa aaa aaa`.
/// Cap those so they are refused and never shown as Strong or Excellent.
fn is_repeated_or_low_diversity(password: &str) -> bool {
    let compact: String = password
        .chars()
        .filter(|c| !c.is_whitespace() && *c != '-' && *c != '_')
        .collect();
    if compact.is_empty() {
        return true;
    }
    let unique: std::collections::HashSet<char> = compact.chars().collect();
    if unique.len() <= 2 && compact.chars().count() >= 8 {
        return true;
    }
    let words: Vec<&str> = password
        .split(|c: char| c.is_whitespace() || c == '-' || c == '_')
        .filter(|w| !w.is_empty())
        .collect();
    if words.len() >= 3 {
        let first = words[0];
        if words.iter().all(|word| word.eq_ignore_ascii_case(first)) {
            return true;
        }
    }
    false
}

/// How hard any password is to guess, from 0 to 4.
pub fn score(password: &str) -> u8 {
    if is_repeated_or_low_diversity(password) { 0 } else { u8::from(zxcvbn(password, &[]).score()) }
}

pub fn evaluate(password: &str) -> PasswordStrength {
    let estimate = zxcvbn(password, &[]);
    let mut score = score(password);
    let long_enough = password.chars().count() >= MIN_LENGTH;
    let accepted = long_enough && score >= MIN_ACCEPT_SCORE;
    if !accepted {
        // Never call a refused password "Strong".
        score = score.min(2);
    }
    let label = match score {
        0 => "Very weak",
        1 => "Weak",
        2 => "Fair",
        3 => "Strong",
        _ => "Excellent",
    };
    let message = if accepted {
        "This Master Password meets Strongbox requirements.".into()
    } else if !long_enough {
        "Use at least 12 characters, or a 6-word passphrase.".into()
    } else if is_repeated_or_low_diversity(password) {
        "That Master Password is too easy to guess. Use a longer unique password or a 6-word passphrase.".into()
    } else if let Some(feedback) = estimate.feedback() {
        let warning = feedback.warning().map(|w| w.to_string()).unwrap_or_default();
        let suggestions = feedback
            .suggestions()
            .iter()
            .map(|s| s.to_string())
            .collect::<Vec<_>>()
            .join(" ");
        let detail = [warning, suggestions]
            .into_iter()
            .filter(|part| !part.trim().is_empty())
            .collect::<Vec<_>>()
            .join(" ");
        if detail.is_empty() {
            "That Master Password is too easy to guess. Use a longer unique password or a 6-word passphrase.".into()
        } else {
            format!("That Master Password is too easy to guess. {detail}")
        }
    } else {
        "That Master Password is too easy to guess. Use a longer unique password or a 6-word passphrase.".into()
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
        for password in [
            "password",
            "short",
            "123456789012",
            "Password1234",
            "MasterPassword-TEST",
            "aaaaaaaaaaaaaaaa",
            "aaa aaa aaa aaa aaa aaa",
        ] {
            let result = evaluate(password);
            assert!(!result.accepted);
        }
    }

    #[test]
    fn weak_passwords_are_never_rated_strong_or_excellent() {
        for password in ["Password1234", "aaaaaaaaaaaaaaaa", "aaa aaa aaa aaa aaa aaa"] {
            let result = evaluate(password);
            assert!(!result.accepted, "{password} must be refused");
            assert!(
                result.label != "Strong" && result.label != "Excellent",
                "{password} must not be rated Strong or Excellent, got {}",
                result.label
            );
            assert!(result.score < 3, "{password} scored {}", result.score);
        }
    }

    #[test]
    fn accepts_long_mixed_or_six_word_passphrase() {
        assert!(evaluate("Copper-Meadow-Lantern-91-TEST").accepted);
        assert!(evaluate("k9#mQ2!vL8pR4wXz7nT").accepted);
        assert!(evaluate("abacus-abdomen-abdominal-abide-abiding-ability").accepted);
    }
}

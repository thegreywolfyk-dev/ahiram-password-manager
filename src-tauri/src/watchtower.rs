use std::collections::HashMap;

use crate::models::{Category, ItemSummary, ReusedGroup, VaultItem, WatchtowerReport};

pub fn analyze(items: &[VaultItem]) -> WatchtowerReport {
    let mut weak = Vec::new();
    let mut short = Vec::new();
    let mut missing_totp = Vec::new();
    let mut by_password: HashMap<String, Vec<ItemSummary>> = HashMap::new();

    for item in items {
        if item.category != Category::Login && item.category != Category::ApiKey {
            continue;
        }
        let password = item.payload.password.trim();
        if password.is_empty() {
            continue;
        }
        let summary = item.summary();
        if password.chars().count() < 12 {
            short.push(summary.clone());
        }
        if is_weak(password) {
            weak.push(summary.clone());
        }
        if item.category == Category::Login && item.payload.totp.trim().is_empty() {
            missing_totp.push(summary.clone());
        }
        by_password.entry(password.to_string()).or_default().push(summary);
    }

    let reused = by_password
        .into_values()
        .filter(|group| group.len() > 1)
        .map(|items| ReusedGroup {
            count: items.len(),
            items,
        })
        .collect();

    WatchtowerReport {
        weak,
        short,
        reused,
        missing_totp,
    }
}

fn is_weak(password: &str) -> bool {
    let len = password.chars().count();
    if len < 8 {
        return true;
    }
    let classes = [
        password.chars().any(|c| c.is_ascii_lowercase()),
        password.chars().any(|c| c.is_ascii_uppercase()),
        password.chars().any(|c| c.is_ascii_digit()),
        password.chars().any(|c| !c.is_ascii_alphanumeric()),
    ]
    .into_iter()
    .filter(|v| *v)
    .count();
    classes < 3 || COMMON.contains(&password.to_lowercase().as_str())
}

const COMMON: &[&str] = &[
    "password", "password1", "12345678", "123456789", "qwerty", "letmein", "welcome", "admin",
    "iloveyou", "monkey", "dragon", "football", "abc123", "11111111",
];

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::ItemPayload;

    fn login(id: &str, password: &str) -> VaultItem {
        VaultItem {
            id: id.into(),
            category: Category::Login,
            favorite: false,
            created_at: 0,
            updated_at: 0,
            unreadable: false,
            payload: ItemPayload {
                title: id.into(),
                password: password.into(),
                username: "user".into(),
                ..Default::default()
            },
        }
    }

    #[test]
    fn flags_weak_short_and_reused() {
        let items = vec![
            login("a", "password"),
            login("b", "short"),
            login("c", "Correct-Horse-Battery-9"),
            login("d", "Correct-Horse-Battery-9"),
        ];
        let report = analyze(&items);
        assert!(report.weak.iter().any(|i| i.id == "a"));
        assert!(report.short.iter().any(|i| i.id == "b"));
        assert_eq!(report.reused.len(), 1);
        assert_eq!(report.reused[0].count, 2);
    }
}

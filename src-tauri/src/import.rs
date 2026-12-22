use std::collections::HashMap;
use std::io::Cursor;

use crate::error::{AppError, AppResult};
use crate::models::{Category, ItemPayload, SecretText, VaultItem};

#[derive(Debug, Clone)]
pub struct ParsedImport {
    pub format: String,
    pub items: Vec<VaultItem>,
    pub skipped: usize,
}

pub fn parse_csv(contents: &str, now: i64) -> AppResult<ParsedImport> {
    let mut reader = csv::ReaderBuilder::new()
        .flexible(true)
        .trim(csv::Trim::Headers)
        .from_reader(Cursor::new(contents.as_bytes()));
    let headers = reader
        .headers()
        .map_err(|e| AppError::msg(format!("Could not read CSV headers: {e}")))?
        .clone();
    let header_map = index_headers(&headers);
    let format = detect_format(&header_map)?;

    let mut items = Vec::new();
    let mut skipped = 0usize;
    for result in reader.records() {
        let record = result?;
        match row_to_item(&format, &header_map, &record, now) {
            Some(item) => items.push(item),
            None => skipped += 1,
        }
    }
    Ok(ParsedImport { format, items, skipped })
}

fn index_headers(headers: &csv::StringRecord) -> HashMap<String, usize> {
    let mut map = HashMap::new();
    for (i, h) in headers.iter().enumerate() {
        map.insert(normalize_header(h), i);
    }
    map
}

fn normalize_header(value: &str) -> String {
    value.trim().trim_start_matches('\u{feff}').to_ascii_lowercase()
}

fn detect_format(headers: &HashMap<String, usize>) -> AppResult<String> {
    let has = |name: &str| headers.contains_key(name);
    if has("category") && has("title") && (has("card_number") || has("license_key") || has("api_secret")) {
        return Ok("strongbox".into());
    }
    if has("otpauth") && has("title") && has("username") && has("password") && has("favorite") {
        return Ok("1password".into());
    }
    if has("otpauth") && has("title") && has("username") && has("password") {
        return Ok("apple".into());
    }
    if has("title") && has("url") && has("username") && has("password") && has("notes") && !has("name") {
        return Ok("apple".into());
    }
    if has("name") && has("url") && has("username") && has("password") {
        return Ok("chrome_edge".into());
    }
    if has("title") && has("website") && has("username") && has("password") {
        return Ok("1password".into());
    }
    if has("title") && has("username") && has("password") {
        return Ok("1password".into());
    }
    Err(AppError::msg(
        "Unrecognized CSV format. Supported exports: Google/Chrome, Apple/iPhone, Microsoft Edge, and 1Password.",
    ))
}

fn field<'a>(headers: &HashMap<String, usize>, record: &'a csv::StringRecord, names: &[&str]) -> &'a str {
    for name in names {
        if let Some(idx) = headers.get(*name) {
            if let Some(value) = record.get(*idx) {
                return value;
            }
        }
    }
    ""
}

fn text_field(headers: &HashMap<String, usize>, record: &csv::StringRecord, names: &[&str]) -> String {
    field(headers, record, names).trim().to_string()
}

fn secret_field(headers: &HashMap<String, usize>, record: &csv::StringRecord, names: &[&str]) -> String {
    field(headers, record, names).to_string()
}

fn row_to_item(
    format: &str,
    headers: &HashMap<String, usize>,
    record: &csv::StringRecord,
    now: i64,
) -> Option<VaultItem> {
    let (title, url, username, password, notes, totp, tags, favorite) = match format {
        "chrome_edge" => {
            let name = text_field(headers, record, &["name"]);
            let url = text_field(headers, record, &["url"]);
            let username = text_field(headers, record, &["username"]);
            let password = secret_field(headers, record, &["password"]);
            let notes = secret_field(headers, record, &["note", "notes"]);
            let title = if !name.is_empty() {
                name
            } else if !url.is_empty() {
                url.clone()
            } else {
                username.clone()
            };
            (title, url, username, password, notes, String::new(), Vec::new(), false)
        }
        "apple" => {
            let title = text_field(headers, record, &["title", "name"]);
            let url = text_field(headers, record, &["url", "website"]);
            let username = text_field(headers, record, &["username"]);
            let password = secret_field(headers, record, &["password"]);
            let notes = secret_field(headers, record, &["notes", "note"]);
            let totp = secret_field(headers, record, &["otpauth", "otp", "totp"]);
            (title, url, username, password, notes, totp, Vec::new(), false)
        }
        _ => {
            let title = text_field(headers, record, &["title", "name"]);
            let url = text_field(headers, record, &["url", "website"]);
            let username = text_field(headers, record, &["username"]);
            let password = secret_field(headers, record, &["password"]);
            let notes = secret_field(headers, record, &["notes", "note"]);
            let totp = secret_field(headers, record, &["otpauth", "one-time password", "otp"]);
            let tags = field(headers, record, &["tags"])
                .split([',', ';'])
                .map(|s| s.trim().to_string())
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>();
            let favorite = matches!(
                field(headers, record, &["favorite"]).trim().to_ascii_lowercase().as_str(),
                "true" | "1" | "yes"
            );
            let archived = matches!(
                field(headers, record, &["archived"]).trim().to_ascii_lowercase().as_str(),
                "true" | "1" | "yes"
            );
            let mut tags = tags;
            if archived {
                tags.push("archived".into());
            }
            (title, url, username, password, notes, totp, tags, favorite)
        }
    };

    if format != "strongbox"
        && title.trim().is_empty()
        && username.trim().is_empty()
        && password.trim().is_empty()
        && url.trim().is_empty()
    {
        return None;
    }

    if format == "strongbox" {
        if field(headers, record, &["title"]).trim().is_empty()
            && field(headers, record, &["card_number"]).trim().is_empty()
            && field(headers, record, &["notes"]).trim().is_empty()
        {
            return None;
        }
        let category = Category::parse(field(headers, record, &["category"]).trim()).unwrap_or(Category::Login);
        let tags = field(headers, record, &["tags"])
            .split([',', ';'])
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .collect::<Vec<_>>();
        let favorite = matches!(
            field(headers, record, &["favorite"]).trim().to_ascii_lowercase().as_str(),
            "true" | "1" | "yes"
        );
        let id = text_field(headers, record, &["id"]);
        let created_at = field(headers, record, &["created_at"]).trim().parse().unwrap_or(now);
        let updated_at = field(headers, record, &["updated_at"]).trim().parse().unwrap_or(now);
        return Some(VaultItem {
            id,
            category,
            favorite,
            created_at,
            updated_at,
            unreadable: false,
            payload: ItemPayload {
                title: text_field(headers, record, &["title"]),
                username: text_field(headers, record, &["username"]),
                password: SecretText::from(secret_field(headers, record, &["password"])),
                previous_password: Default::default(),
                group: text_field(headers, record, &["group"]),
                url: text_field(headers, record, &["url"]),
                notes: SecretText::from(secret_field(headers, record, &["notes"])),
                totp: SecretText::from(secret_field(headers, record, &["totp"])),
                tags,
                cardholder: text_field(headers, record, &["cardholder"]),
                card_number: SecretText::from(secret_field(headers, record, &["card_number"])),
                card_expiry: text_field(headers, record, &["card_expiry"]),
                card_cvv: SecretText::from(secret_field(headers, record, &["card_cvv"])),
                card_pin: SecretText::from(secret_field(headers, record, &["card_pin"])),
                api_key: SecretText::from(secret_field(headers, record, &["api_key"])),
                api_secret: SecretText::from(secret_field(headers, record, &["api_secret"])),
                license_key: SecretText::from(secret_field(headers, record, &["license_key"])),
                codes: SecretText::from(secret_field(headers, record, &["codes"])),
                linked: String::new(),
            },
        });
    }

    let category = if password.is_empty() && !notes.is_empty() && username.is_empty() && url.is_empty() {
        Category::Note
    } else {
        Category::Login
    };

    Some(VaultItem {
        id: uuid::Uuid::new_v4().to_string(),
        category,
        favorite,
        created_at: now,
        updated_at: now,
        unreadable: false,
        payload: ItemPayload {
            title: if title.trim().is_empty() { "Imported item".into() } else { title },
            username,
            password: SecretText::from(password),
            url,
            notes: SecretText::from(notes),
            totp: SecretText::from(totp),
            tags,
            ..Default::default()
        },
    })
}

pub fn duplicate_key(item: &VaultItem) -> Option<String> {
    let title = item.payload.title.trim().to_ascii_lowercase();
    let url = item.payload.url.trim().to_ascii_lowercase();
    let username = item.payload.username.trim().to_ascii_lowercase();
    if title.is_empty() && url.is_empty() && username.is_empty() {
        return None;
    }
    if url.is_empty() && username.is_empty() && title.is_empty() {
        return None;
    }
    // Notes and cards usually have no website or username. Matching only those empty
    // fields would collapse every note into one duplicate. Title is required, and a
    // match is refused when every identifying field is empty.
    if title.is_empty() {
        return None;
    }
    Some(format!("{}|{}|{}|{}", item.category.as_str(), title, url, username))
}

pub fn merge_nonempty(existing: &VaultItem, mut incoming: VaultItem) -> VaultItem {
    incoming.id = existing.id.clone();
    incoming.created_at = existing.created_at;
    incoming.favorite = incoming.favorite || existing.favorite;
    macro_rules! keep {
        ($field:ident) => {
            if incoming.payload.$field.trim().is_empty() {
                incoming.payload.$field = existing.payload.$field.clone();
            }
        };
    }
    keep!(title);
    keep!(username);
    keep!(password);
    keep!(previous_password);
    keep!(group);
    keep!(url);
    keep!(notes);
    keep!(totp);
    keep!(cardholder);
    keep!(card_number);
    keep!(card_expiry);
    keep!(card_cvv);
    keep!(card_pin);
    keep!(api_key);
    keep!(api_secret);
    keep!(license_key);
    keep!(codes);
    keep!(linked);
    if incoming.payload.tags.is_empty() {
        incoming.payload.tags = existing.payload.tags.clone();
    }
    incoming
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_chrome_csv() {
        let csv = "name,url,username,password,note\nGitHub,https://github.com/login,octocat,chrome-secret,work note\n";
        let parsed = parse_csv(csv, 1).unwrap();
        assert_eq!(parsed.format, "chrome_edge");
        assert_eq!(parsed.items.len(), 1);
        assert_eq!(parsed.items[0].payload.title, "GitHub");
        assert_eq!(parsed.items[0].payload.username, "octocat");
        assert_eq!(parsed.items[0].payload.password, "chrome-secret");
        assert_eq!(parsed.items[0].payload.notes, "work note");
    }

    #[test]
    fn parses_edge_csv_without_note_column() {
        let csv = "name,url,username,password\nMail,https://mail.example,ada,edge-secret\n";
        let parsed = parse_csv(csv, 1).unwrap();
        assert_eq!(parsed.items[0].payload.password, "edge-secret");
    }

    #[test]
    fn parses_apple_csv_with_otpauth() {
        let csv = "Title,URL,Username,Password,Notes,OTPAuth\nApple ID,https://appleid.apple.com,jane,apple-secret,icloud,otpauth://totp/Apple:jane?secret=JBSWY3DPEHPK3PXP&issuer=Apple\n";
        let parsed = parse_csv(csv, 1).unwrap();
        assert_eq!(parsed.format, "apple");
        assert_eq!(parsed.items[0].payload.totp.contains("JBSWY3DPEHPK3PXP"), true);
        assert_eq!(parsed.items[0].payload.username, "jane");
    }

    #[test]
    fn parses_1password_csv() {
        let csv = "Title,Url,Username,Password,OTPAuth,Favorite,Archived,Tags,Notes\nBank,https://bank.example,sam,onepass-secret,otpauth://totp/Bank:sam?secret=JBSWY3DPEHPK3PXP,true,false,finance,checking\n";
        let parsed = parse_csv(csv, 1).unwrap();
        assert_eq!(parsed.format, "1password");
        assert!(parsed.items[0].favorite);
        assert_eq!(parsed.items[0].payload.tags, vec!["finance".to_string()]);
        assert_eq!(parsed.items[0].payload.password, "onepass-secret");
    }
}

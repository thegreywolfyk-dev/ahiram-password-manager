use std::fmt;
use std::ops::Deref;

use serde::{Deserialize, Serialize};
use zeroize::{Zeroize, ZeroizeOnDrop};

/// Self-wiping secret text. Dropping or zeroizing clears the buffer.
#[derive(Clone, Default, Serialize, Deserialize, Zeroize, ZeroizeOnDrop)]
#[serde(transparent)]
pub struct SecretText(String);

impl SecretText {
    pub fn new(value: impl Into<String>) -> Self {
        Self(value.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }
}

impl Deref for SecretText {
    type Target = str;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl AsRef<str> for SecretText {
    fn as_ref(&self) -> &str {
        &self.0
    }
}

impl fmt::Debug for SecretText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("[secret]")
    }
}

impl fmt::Display for SecretText {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

impl From<String> for SecretText {
    fn from(value: String) -> Self {
        Self(value)
    }
}

impl From<&str> for SecretText {
    fn from(value: &str) -> Self {
        Self(value.to_string())
    }
}

impl PartialEq for SecretText {
    fn eq(&self, other: &Self) -> bool {
        self.0 == other.0
    }
}

impl PartialEq<str> for SecretText {
    fn eq(&self, other: &str) -> bool {
        self.0 == other
    }
}

impl PartialEq<&str> for SecretText {
    fn eq(&self, other: &&str) -> bool {
        self.0 == *other
    }
}

impl PartialEq<String> for SecretText {
    fn eq(&self, other: &String) -> bool {
        &self.0 == other
    }
}

impl Eq for SecretText {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Category {
    Login,
    Card,
    ApiKey,
    Note,
    Codes,
}

impl Category {
    pub fn as_str(self) -> &'static str {
        match self {
            Category::Login => "login",
            Category::Card => "card",
            Category::ApiKey => "api_key",
            Category::Note => "note",
            Category::Codes => "codes",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "login" => Some(Category::Login),
            "card" => Some(Category::Card),
            "api_key" => Some(Category::ApiKey),
            "note" => Some(Category::Note),
            "codes" => Some(Category::Codes),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, Default, Zeroize)]
pub struct ItemPayload {
    pub title: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub password: SecretText,
    /// The password before the last change, in case a site refused the new one.
    #[serde(default)]
    pub previous_password: SecretText,
    #[serde(default)]
    pub url: String,
    #[serde(default)]
    pub notes: SecretText,
    #[serde(default)]
    pub totp: SecretText,
    #[serde(default)]
    pub tags: Vec<String>,
    /// The group the person chose. Empty means sorted by address.
    #[serde(default)]
    pub group: String,
    #[serde(default)]
    pub cardholder: String,
    #[serde(default)]
    pub card_number: SecretText,
    #[serde(default)]
    pub card_expiry: String,
    #[serde(default)]
    pub card_cvv: SecretText,
    #[serde(default)]
    pub card_pin: SecretText,
    #[serde(default)]
    pub api_key: SecretText,
    #[serde(default)]
    pub api_secret: SecretText,
    #[serde(default)]
    pub license_key: SecretText,
    /// Backup codes, one per line. See codes.rs.
    #[serde(default)]
    pub codes: SecretText,
    /// The login these codes belong to.
    #[serde(default)]
    pub linked: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultItem {
    pub id: String,
    pub category: Category,
    pub favorite: bool,
    pub created_at: i64,
    pub updated_at: i64,
    #[serde(default)]
    pub unreadable: bool,
    #[serde(flatten)]
    pub payload: ItemPayload,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemSummary {
    pub id: String,
    pub category: Category,
    pub favorite: bool,
    pub title: String,
    pub subtitle: String,
    pub url: String,
    pub tags: Vec<String>,
    #[serde(default)]
    pub group: String,
    #[serde(default)]
    pub linked: String,
    pub updated_at: i64,
    pub has_totp: bool,
    #[serde(default)]
    pub unreadable: bool,
    #[serde(default)]
    pub error: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemEditView {
    pub id: String,
    pub category: Category,
    pub favorite: bool,
    pub created_at: i64,
    pub updated_at: i64,
    pub title: String,
    pub username: String,
    pub url: String,
    pub tags: Vec<String>,
    pub cardholder: String,
    pub card_expiry: String,
    pub has_password: bool,
    pub has_notes: bool,
    pub has_totp: bool,
    pub has_card_number: bool,
    pub has_card_cvv: bool,
    pub has_card_pin: bool,
    pub has_api_key: bool,
    pub has_api_secret: bool,
    pub has_license_key: bool,
    #[serde(default)]
    pub has_codes: bool,
    #[serde(default)]
    pub linked: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct ItemSecretPatch {
    #[serde(default)]
    pub password: Option<String>,
    #[serde(default)]
    pub notes: Option<String>,
    #[serde(default)]
    pub totp: Option<String>,
    #[serde(default)]
    pub card_number: Option<String>,
    #[serde(default)]
    pub card_cvv: Option<String>,
    #[serde(default)]
    pub card_pin: Option<String>,
    #[serde(default)]
    pub api_key: Option<String>,
    #[serde(default)]
    pub api_secret: Option<String>,
    #[serde(default)]
    pub license_key: Option<String>,
    #[serde(default)]
    pub codes: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ItemDetailView {
    pub id: String,
    pub category: Category,
    pub favorite: bool,
    pub created_at: i64,
    pub updated_at: i64,
    pub title: String,
    pub username: String,
    pub url: String,
    pub notes: String,
    pub tags: Vec<String>,
    pub cardholder: String,
    pub card_expiry: String,
    pub has_notes: bool,
    pub has_password: bool,
    pub has_previous_password: bool,
    pub has_totp: bool,
    pub has_card_number: bool,
    pub has_card_cvv: bool,
    pub has_card_pin: bool,
    pub has_api_key: bool,
    pub has_api_secret: bool,
    pub has_license_key: bool,
    pub has_codes: bool,
    pub linked: String,
}

/// The line under a set of backup codes: whose they are and how many are left.
pub fn codes_line(username: &str, codes: &str) -> String {
    let left = format!("{} left", crate::codes::left(codes));
    if username.is_empty() { left } else { format!("{username} · {left}") }
}

impl VaultItem {
    pub fn summary(&self) -> ItemSummary {
        let subtitle = match self.category {
            Category::Login => {
                if !self.payload.username.is_empty() {
                    self.payload.username.clone()
                } else {
                    self.payload.url.clone()
                }
            }
            Category::Card => "Payment card".into(),
            Category::ApiKey => {
                if !self.payload.username.is_empty() {
                    self.payload.username.clone()
                } else {
                    "API key".into()
                }
            }
            Category::Note => "Secure note".into(),
            Category::Codes => codes_line(&self.payload.username, &self.payload.codes),
        };
        ItemSummary {
            id: self.id.clone(),
            category: self.category,
            favorite: self.favorite,
            title: self.payload.title.clone(),
            subtitle,
            url: self.payload.url.clone(),
            tags: self.payload.tags.clone(),
            group: self.payload.group.clone(),
            linked: self.payload.linked.clone(),
            updated_at: self.updated_at,
            has_totp: !self.payload.totp.trim().is_empty(),
            unreadable: self.unreadable,
            error: if self.unreadable {
                Some("This item could not be read. It is shown as an error so a blank save cannot overwrite it.".into())
            } else {
                None
            },
        }
    }
}

impl VaultItem {
    pub fn edit_view(&self) -> ItemEditView {
        ItemEditView {
            id: self.id.clone(),
            category: self.category,
            favorite: self.favorite,
            created_at: self.created_at,
            updated_at: self.updated_at,
            title: self.payload.title.clone(),
            username: self.payload.username.clone(),
            url: self.payload.url.clone(),
            tags: self.payload.tags.clone(),
            cardholder: self.payload.cardholder.clone(),
            card_expiry: self.payload.card_expiry.clone(),
            has_password: !self.payload.password.is_empty(),
            has_notes: !self.payload.notes.is_empty(),
            has_totp: !self.payload.totp.trim().is_empty(),
            has_card_number: !self.payload.card_number.is_empty(),
            has_card_cvv: !self.payload.card_cvv.is_empty(),
            has_card_pin: !self.payload.card_pin.is_empty(),
            has_api_key: !self.payload.api_key.is_empty(),
            has_api_secret: !self.payload.api_secret.is_empty(),
            has_license_key: !self.payload.license_key.is_empty(),
            has_codes: !self.payload.codes.is_empty(),
            linked: self.payload.linked.clone(),
        }
    }

    pub fn detail_view(&self) -> ItemDetailView {
        ItemDetailView {
            id: self.id.clone(),
            category: self.category,
            favorite: self.favorite,
            created_at: self.created_at,
            updated_at: self.updated_at,
            title: self.payload.title.clone(),
            username: self.payload.username.clone(),
            url: self.payload.url.clone(),
            notes: String::new(),
            tags: self.payload.tags.clone(),
            cardholder: self.payload.cardholder.clone(),
            card_expiry: self.payload.card_expiry.clone(),
            has_notes: !self.payload.notes.is_empty(),
            has_password: !self.payload.password.is_empty(),
            has_previous_password: !self.payload.previous_password.is_empty(),
            has_totp: !self.payload.totp.trim().is_empty(),
            has_card_number: !self.payload.card_number.is_empty(),
            has_card_cvv: !self.payload.card_cvv.is_empty(),
            has_card_pin: !self.payload.card_pin.is_empty(),
            has_api_key: !self.payload.api_key.is_empty(),
            has_api_secret: !self.payload.api_secret.is_empty(),
            has_license_key: !self.payload.license_key.is_empty(),
            has_codes: !self.payload.codes.is_empty(),
            linked: self.payload.linked.clone(),
        }
    }

    pub fn secret_field(&self, field: &str) -> Option<&str> {
        let value = match field {
            "password" => self.payload.password.as_str(),
            "previous_password" => self.payload.previous_password.as_str(),
            "card_number" => self.payload.card_number.as_str(),
            "card_cvv" => self.payload.card_cvv.as_str(),
            "card_pin" => self.payload.card_pin.as_str(),
            "api_key" => self.payload.api_key.as_str(),
            "api_secret" => self.payload.api_secret.as_str(),
            "license_key" => self.payload.license_key.as_str(),
            "codes" => self.payload.codes.as_str(),
            "totp" => self.payload.totp.as_str(),
            "notes" => self.payload.notes.as_str(),
            "username" => self.payload.username.as_str(),
            "url" => self.payload.url.as_str(),
            "cardholder" => self.payload.cardholder.as_str(),
            "card_expiry" => self.payload.card_expiry.as_str(),
            _ => return None,
        };
        Some(value)
    }
}

/// One thing the assistant asked for, and how it ended.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Activity {
    pub at: i64,
    pub kind: String,
    pub site: String,
    /// The login or card that was used.
    pub used: String,
    pub note: String,
    pub result: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppSettings {
    pub auto_lock_minutes: u32,
    pub clipboard_clear_seconds: u32,
    pub quick_search_shortcut: String,
    pub hello_enabled: bool,
    pub backup_keep: u32,
    #[serde(default)]
    pub backup_primary_dir: String,
    #[serde(default)]
    pub backup_secondary_dir: String,
    #[serde(default)]
    pub totp_enabled: bool,
    #[serde(default)]
    pub last_secondary_backup_at: i64,
    #[serde(default)]
    pub last_secondary_reminder_at: i64,
    #[serde(default)]
    pub pending_backup_verify: String,
}

impl Default for AppSettings {
    fn default() -> Self {
        Self {
            auto_lock_minutes: 5,
            clipboard_clear_seconds: 30,
            quick_search_shortcut: "Ctrl+Shift+Space".into(),
            hello_enabled: false,
            backup_keep: 14,
            backup_primary_dir: String::new(),
            backup_secondary_dir: String::new(),
            totp_enabled: false,
            last_secondary_backup_at: 0,
            last_secondary_reminder_at: 0,
            pending_backup_verify: String::new(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultStatus {
    pub initialized: bool,
    pub locked: bool,
    pub vault_id: Option<String>,
    pub hello_available: bool,
    pub hello_enabled: bool,
    /// A USB stick opens this vault.
    pub stick_enabled: bool,
    /// Neither Windows Hello nor the stick works until the Master Password was given once more.
    pub hello_requires_master_password: bool,
    pub data_dir: String,
    pub test_version_banner: bool,
    pub test_version_banner_text: String,
    pub os: crate::osinfo::OsCapabilities,
    pub restore_safety_copy: Option<String>,
    #[serde(default)]
    pub restore_recovery_notice: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupHealth {
    pub newest_backup_at: Option<i64>,
    pub newest_age_days: Option<i64>,
    pub stale: bool,
    pub primary_missing: bool,
    pub secondary_configured: bool,
    pub secondary_missing: bool,
    pub secondary_reminder: bool,
    pub pending_verify: bool,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ExportResult {
    pub path: String,
    pub encrypted: bool,
    pub warning: String,
    #[serde(default)]
    pub damaged_items: Vec<DamagedExportItem>,
    #[serde(default)]
    pub skipped_items: Vec<DamagedExportItem>,
    #[serde(default)]
    pub needs_skip_confirmation: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DamagedExportItem {
    pub id: String,
    pub title: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CreateVaultResult {
    pub secret_key: String,
    pub vault_id: String,
    pub created_at: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmergencyKitView {
    pub vault_id: String,
    pub secret_key: String,
    pub created_at: String,
    pub saved_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EmergencyKitSaveResult {
    pub path: String,
    pub warning: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TotpCode {
    pub code: String,
    pub period: u32,
    pub remaining: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneratorOptions {
    pub length: u32,
    pub uppercase: bool,
    pub lowercase: bool,
    pub numbers: bool,
    pub symbols: bool,
    pub passphrase: bool,
    pub word_count: u32,
    pub separator: String,
}

impl Default for GeneratorOptions {
    fn default() -> Self {
        Self {
            length: 20,
            uppercase: true,
            lowercase: true,
            numbers: true,
            symbols: true,
            passphrase: false,
            word_count: 5,
            separator: "-".into(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportPreview {
    pub import_id: String,
    pub format: String,
    pub total: usize,
    pub importable: usize,
    pub skipped: usize,
    pub duplicates: Vec<ImportDuplicate>,
    pub sample_titles: Vec<String>,
    pub source_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportDuplicate {
    pub title: String,
    pub username: String,
    pub url: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DuplicatePolicy {
    Skip,
    Overwrite,
    KeepBoth,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ImportCommitResult {
    pub imported: usize,
    pub skipped: usize,
    pub overwritten: usize,
    pub source_path: Option<String>,
    pub plaintext_csv_warning: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatchtowerReport {
    pub weak: Vec<ItemSummary>,
    pub short: Vec<ItemSummary>,
    pub reused: Vec<ReusedGroup>,
    pub missing_totp: Vec<ItemSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ReusedGroup {
    pub count: usize,
    pub items: Vec<ItemSummary>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackupInfo {
    pub path: String,
    pub file_name: String,
    pub created_at: i64,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HelloStatus {
    pub available: bool,
    pub enabled: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StickStatus {
    pub available: bool,
    pub enabled: bool,
    pub message: String,
    /// The stick was pulled out too early the last time, so its old code still works.
    pub behind: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StickChoice {
    pub root: String,
    pub label: String,
}

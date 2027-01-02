export type Category = "login" | "card" | "api_key" | "note" | "codes";

export interface OsCapabilities {
  os_name: string;
  build_number: number;
  windows_11_or_newer: boolean;
  windows_10_or_newer: boolean;
  mica_supported: boolean;
  capture_exclusion_supported: boolean;
  capture_exclusion_active: boolean;
  hello_hardware_note: string;
  notice: string;
}

export interface VaultStatus {
  initialized: boolean;
  locked: boolean;
  vault_id: string | null;
  hello_available: boolean;
  hello_enabled: boolean;
  stick_enabled?: boolean;
  hello_requires_master_password: boolean;
  data_dir: string;
  test_version_banner: boolean;
  test_version_banner_text: string;
  os: OsCapabilities;
  restore_safety_copy?: string | null;
  restore_recovery_notice?: string | null;
}

export interface EmergencyKitView {
  vault_id: string;
  secret_key: string;
  created_at: string;
  saved_path?: string | null;
}

export interface EmergencyKitSaveResult {
  path: string;
  warning?: string | null;
}

export interface PasswordStrength {
  score: number;
  label: string;
  accepted: boolean;
  message: string;
}

export interface BackupHealth {
  newest_backup_at: number | null;
  newest_age_days: number | null;
  stale: boolean;
  primary_missing: boolean;
  secondary_configured: boolean;
  secondary_missing: boolean;
  secondary_reminder: boolean;
  pending_verify: boolean;
  warnings: string[];
}

export interface DamagedExportItem {
  id: string;
  title: string;
}

export interface ExportResult {
  path: string;
  encrypted: boolean;
  warning: string;
  damaged_items?: DamagedExportItem[];
  skipped_items?: DamagedExportItem[];
  needs_skip_confirmation?: boolean;
}

export interface CreateVaultResult {
  secret_key: string;
  vault_id: string;
  created_at: string;
}

export interface AssistantSettings {
  login: boolean;
  signup: boolean;
  card: boolean;
  in_chat: boolean;
  away_until: number;
  connected: boolean;
  program: string;
}

export interface AssistantActivity {
  at: number;
  kind: "login" | "signup" | "card";
  site: string;
  used: string;
  note: string;
  result: string;
}

/** What the assistant asks, and the logins or cards that fit. */
export interface AssistantRequest {
  id: number;
  kind: "login" | "signup" | "card";
  page: string;
  path: string;
  host: string;
  note: string;
  username: string;
  choices: { id: string; title: string; detail: string }[];
}

export interface ItemSummary {
  id: string;
  category: Category;
  favorite: boolean;
  title: string;
  subtitle: string;
  url: string;
  tags: string[];
  group?: string;
  linked?: string;
  updated_at: number;
  has_totp: boolean;
  unreadable?: boolean;
  error?: string | null;
}

export interface ItemDetailView {
  id: string;
  category: Category;
  favorite: boolean;
  created_at: number;
  updated_at: number;
  title: string;
  username: string;
  url: string;
  notes: string;
  tags: string[];
  cardholder: string;
  card_expiry: string;
  has_notes: boolean;
  has_password: boolean;
  has_previous_password?: boolean;
  has_totp: boolean;
  has_card_number: boolean;
  has_card_cvv: boolean;
  has_card_pin: boolean;
  has_api_key: boolean;
  has_api_secret: boolean;
  has_license_key: boolean;
  has_codes?: boolean;
  linked?: string;
}

export interface ItemEditView {
  id: string;
  category: Category;
  favorite: boolean;
  created_at: number;
  updated_at: number;
  title: string;
  username: string;
  url: string;
  tags: string[];
  cardholder: string;
  card_expiry: string;
  has_password: boolean;
  has_notes: boolean;
  has_totp: boolean;
  has_card_number: boolean;
  has_card_cvv: boolean;
  has_card_pin: boolean;
  has_api_key: boolean;
  has_api_secret: boolean;
  has_license_key: boolean;
  has_codes?: boolean;
  linked?: string;
}

export interface ItemSecretPatch {
  password?: string | null;
  notes?: string | null;
  totp?: string | null;
  card_number?: string | null;
  card_cvv?: string | null;
  card_pin?: string | null;
  api_key?: string | null;
  api_secret?: string | null;
  license_key?: string | null;
  codes?: string | null;
}

export interface VaultItem {
  id: string;
  category: Category;
  favorite: boolean;
  created_at: number;
  updated_at: number;
  title: string;
  username: string;
  password: string;
  url: string;
  notes: string;
  totp: string;
  tags: string[];
  cardholder: string;
  card_number: string;
  card_expiry: string;
  card_cvv: string;
  card_pin: string;
  api_key: string;
  api_secret: string;
  license_key: string;
}

export interface AppSettings {
  auto_lock_minutes: number;
  clipboard_clear_seconds: number;
  quick_search_shortcut: string;
  hello_enabled: boolean;
  backup_keep: number;
  backup_primary_dir: string;
  backup_secondary_dir: string;
  totp_enabled: boolean;
  last_secondary_backup_at: number;
  last_secondary_reminder_at: number;
  pending_backup_verify: string;
}

export interface TotpCode {
  code: string;
  period: number;
  remaining: number;
}

export interface GeneratorOptions {
  length: number;
  uppercase: boolean;
  lowercase: boolean;
  numbers: boolean;
  symbols: boolean;
  passphrase: boolean;
  word_count: number;
  separator: string;
}

export interface ImportDuplicate {
  title: string;
  username: string;
  url: string;
}

export interface ImportPreview {
  import_id: string;
  format: string;
  total: number;
  importable: number;
  skipped: number;
  duplicates: ImportDuplicate[];
  sample_titles: string[];
  source_path: string | null;
}

export type DuplicatePolicy = "skip" | "overwrite" | "keep_both";

export interface ImportCommitResult {
  imported: number;
  skipped: number;
  overwritten: number;
  source_path: string | null;
  plaintext_csv_warning: string;
}

export interface WatchtowerReport {
  weak: ItemSummary[];
  short: ItemSummary[];
  reused: { count: number; items: ItemSummary[] }[];
  missing_totp: ItemSummary[];
}

export interface BackupInfo {
  path: string;
  file_name: string;
  created_at: number;
  size_bytes: number;
}

export interface HelloStatus {
  available: boolean;
  enabled: boolean;
  message: string;
}

export interface StickStatus {
  available: boolean;
  enabled: boolean;
  message: string;
  behind: boolean;
}

export interface StickChoice {
  root: string;
  label: string;
}

export type SidebarView =
  | { kind: "all" }
  | { kind: "favorites" }
  | { kind: "category"; category: Category }
  | { kind: "tag"; tag: string }
  | { kind: "watchtower" }
  | { kind: "assistant" }
  | { kind: "settings" }
  | { kind: "trash" };

export type ThemeName = "light" | "dark";

export function emptyItem(category: Category = "login"): VaultItem {
  return {
    id: "",
    category,
    favorite: false,
    created_at: 0,
    updated_at: 0,
    title: "",
    username: "",
    password: "",
    url: "",
    notes: "",
    totp: "",
    tags: [],
    cardholder: "",
    card_number: "",
    card_expiry: "",
    card_cvv: "",
    card_pin: "",
    api_key: "",
    api_secret: "",
    license_key: "",
  };
}

export interface FolderEntry {
  name: string;
  path: string;
  is_folder: boolean;
}

export interface FolderView {
  path: string;
  parent?: string | null;
  places: FolderEntry[];
  entries: FolderEntry[];
}

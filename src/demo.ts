import type {
  AppSettings,
  BackupHealth,
  BackupInfo,
  CreateVaultResult,
  DuplicatePolicy,
  GeneratorOptions,
  ImportCommitResult,
  ImportPreview,
  ItemDetailView,
  PasswordStrength,
  ItemSummary,
  TotpCode,
  VaultItem,
  VaultStatus,
  WatchtowerReport,
} from "./types";

type DemoRecord = VaultItem;

const now = Math.floor(Date.now() / 1000);

function login(
  id: string,
  title: string,
  username: string,
  password: string,
  url: string,
  totp: string,
  favorite: boolean,
  tags: string[],
): DemoRecord {
  return {
    id,
    category: "login",
    favorite,
    created_at: now - 86400,
    updated_at: now - 3600,
    title,
    username,
    password,
    url,
    notes: "",
    totp,
    tags,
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

const records: DemoRecord[] = [
  login("1", "GitHub", "octocat", "Tr0ub4dor&3-demo", "https://github.com/login", "otpauth://totp/GitHub:octocat?secret=JBSWY3DPEHPK3PXP&issuer=GitHub", true, ["work"]),
  login("2", "Fastmail", "ada.lovelace@fastmail.com", "correct-horse-battery-staple", "https://www.fastmail.com", "", true, ["personal"]),
  login("3", "Northshore Bank", "ada.l", "password", "https://bank.northshore.example", "", false, ["finance"]),
  login("4", "Office Wi-Fi", "northshore", "short", "https://router.local", "", false, ["home"]),
  login("5", "Shared Lab", "lab-user", "password", "https://lab.example", "", false, ["work"]),
  {
    id: "6",
    category: "card",
    favorite: false,
    created_at: now - 50000,
    updated_at: now - 8000,
    title: "Visa Everyday",
    username: "",
    password: "",
    url: "",
    notes: "",
    totp: "",
    tags: ["finance"],
    cardholder: "Ada Lovelace",
    card_number: "4111111111111111",
    card_expiry: "09/29",
    card_cvv: "123",
    card_pin: "",
    api_key: "",
    api_secret: "",
    license_key: "",
  },
  {
    id: "7",
    category: "api_key",
    favorite: false,
    created_at: now - 40000,
    updated_at: now - 7000,
    title: "AWS Production",
    username: "ada-admin",
    password: "",
    url: "",
    notes: "",
    totp: "",
    tags: ["work"],
    cardholder: "",
    card_number: "",
    card_expiry: "",
    card_cvv: "",
    card_pin: "",
    api_key: "AKIADEMOKEYEXAMPLE",
    api_secret: "demoSecretValueDoNotUse",
    license_key: "",
  },
  {
    id: "8",
    category: "note",
    favorite: false,
    created_at: now - 30000,
    updated_at: now - 6000,
    title: "Recovery codes",
    username: "",
    password: "",
    url: "",
    notes: "Store printed recovery codes with the Emergency Kit, not in email.",
    totp: "",
    tags: ["personal"],
    cardholder: "",
    card_number: "",
    card_expiry: "",
    card_cvv: "",
    card_pin: "",
    api_key: "",
    api_secret: "",
    license_key: "",
  },
];

function summary(item: DemoRecord): ItemSummary {
  const subtitle =
    item.category === "login"
      ? item.username || item.url
      : item.category === "card"
        ? "Payment card"
        : item.category === "api_key"
          ? item.username || "API key"
          : "Secure note";
  return {
    id: item.id,
    category: item.category,
    favorite: item.favorite,
    title: item.title,
    subtitle,
    url: item.url,
    tags: item.tags,
    updated_at: item.updated_at,
    has_totp: Boolean(item.totp),
  };
}

function detail(item: DemoRecord): ItemDetailView {
  return {
    id: item.id,
    category: item.category,
    favorite: item.favorite,
    created_at: item.created_at,
    updated_at: item.updated_at,
    title: item.title,
    username: item.username,
    url: item.url,
    notes: "",
    tags: item.tags,
    cardholder: item.cardholder,
    card_expiry: item.card_expiry,
    has_notes: Boolean(item.notes),
    has_password: Boolean(item.password),
    has_totp: Boolean(item.totp),
    has_card_number: Boolean(item.card_number),
    has_card_cvv: Boolean(item.card_cvv),
    has_card_pin: Boolean(item.card_pin),
    has_api_key: Boolean(item.api_key),
    has_api_secret: Boolean(item.api_secret),
    has_license_key: Boolean(item.license_key),
  };
}

function find(id: string): DemoRecord {
  const item = records.find((r) => r.id === id);
  if (!item) throw new Error("Item not found");
  return item;
}

let settings: AppSettings = {
  auto_lock_minutes: 5,
  clipboard_clear_seconds: 30,
  quick_search_shortcut: "Ctrl+Shift+Space",
  hello_enabled: false,
  backup_keep: 14,
  backup_primary_dir: "D:\\Ahiram Backups",
  backup_secondary_dir: "E:\\Ahiram Offline",
  totp_enabled: false,
  last_secondary_backup_at: 0,
  last_secondary_reminder_at: 0,
  pending_backup_verify: "",
};

export const demoApi = {
  status: async (): Promise<VaultStatus> => ({
    initialized: true,
    locked: false,
    vault_id: "A3-DEMO01",
    hello_available: false,
    hello_enabled: false,
    hello_requires_master_password: false,
    data_dir: "C:\\Users\\Ada\\AppData\\Local\\StrongboxData",
    test_version_banner: true,
    test_version_banner_text: "Test version: don't store real passwords",
    os: {
      os_name: "Windows 10 or Server (build 20348)",
      build_number: 20348,
      windows_11_or_newer: false,
      windows_10_or_newer: true,
      mica_supported: false,
      capture_exclusion_supported: true,
      capture_exclusion_active: false,
      hello_hardware_note: "Windows Hello is used only when the PC reports it available.",
      notice: "This PC is not Windows 11. Mica/Windows 11 visuals are disabled. Ahiram still runs on Windows 10 build 19045 and this Windows build. Stolen-laptop protection does not depend on BitLocker.",
    },
  }),
  createVault: async (): Promise<CreateVaultResult> => ({
    secret_key: "A3-DEMO01-SAMPLE-KEY00-KEY00-KEY00-KEY00",
    vault_id: "A3-DEMO01",
    created_at: "2026-12-21 07:00 UTC",
  }),
  unlock: async (): Promise<VaultStatus> => demoApi.status(),
  lock: async () => undefined,
  helloStatus: async () => ({ available: true, enabled: false, message: "" }),
  helloTurnOn: async () => undefined,
  stickList: async () => [{ root: "E:\\", label: "KINGSTON (E:)" }],
  stickStatus: async () => ({ available: true, enabled: false, message: "", behind: false }),
  stickTurnOn: async () => undefined,
  stickTurnOff: async () => undefined,
  stickUnlock: async (): Promise<VaultStatus> => demoApi.status(),
  helloTurnOff: async () => undefined,
  helloUnlock: async (): Promise<VaultStatus> => demoApi.status(),
  touch: async () => undefined,
  storedSecretKeyAvailable: async () => true,
  listItems: async (opts: { query?: string; category?: string; tag?: string; favoritesOnly?: boolean }) => {
    const q = (opts.query || "").trim().toLowerCase();
    return records
      .filter((item) => {
        if (opts.favoritesOnly && !item.favorite) return false;
        if (opts.category && item.category !== opts.category) return false;
        if (opts.tag && !item.tags.includes(opts.tag)) return false;
        if (!q) return true;
        const hay = `${item.title} ${item.username} ${item.url} ${item.tags.join(" ")}`.toLowerCase();
        return hay.includes(q);
      })
      .map(summary);
  },
  listTags: async () => ["finance", "home", "personal", "work"],
  getItemDetail: async (id: string) => detail(find(id)),
  getItemForEdit: async (id: string) => {
    const item = find(id);
    return {
      id: item.id,
      category: item.category,
      favorite: item.favorite,
      created_at: item.created_at,
      updated_at: item.updated_at,
      title: item.title,
      username: item.username,
      url: item.url,
      tags: item.tags,
      cardholder: item.cardholder,
      card_expiry: item.card_expiry,
      has_password: Boolean(item.password),
      has_notes: Boolean(item.notes),
      has_totp: Boolean(item.totp),
      has_card_number: Boolean(item.card_number),
      has_card_cvv: Boolean(item.card_cvv),
      has_card_pin: Boolean(item.card_pin),
      has_api_key: Boolean(item.api_key),
      has_api_secret: Boolean(item.api_secret),
      has_license_key: Boolean(item.license_key),
    };
  },
  saveItemEdit: async (item: { id: string; title: string }, _secrets: unknown) => demoApi.saveItem({ ...find(item.id || "1"), ...item } as never),
  revealSecret: async (id: string, field: string) => {
    const item = find(id) as unknown as Record<string, string>;
    return item[field] || "";
  },
  copySecret: async () => undefined,
  saveItem: async (item: VaultItem) => {
    const id = item.id || String(records.length + 1);
    const next = { ...item, id, updated_at: Math.floor(Date.now() / 1000) };
    const idx = records.findIndex((r) => r.id === id);
    if (idx >= 0) records[idx] = next;
    else records.unshift(next);
    return detail(next);
  },
  deleteItem: async (id: string) => {
    const idx = records.findIndex((r) => r.id === id);
    if (idx >= 0) records.splice(idx, 1);
  },
  listTrash: async () => [],
  restoreItem: async () => undefined,
  toggleFavorite: async (id: string) => {
    const item = find(id);
    item.favorite = !item.favorite;
    return detail(item);
  },
  generate: async (options: GeneratorOptions) =>
    options.passphrase ? "calm-river-stone-maple-north" : "K7mQ!v2pL9xR#4tN8wYs",
  generateDiceware: async () => "amber-harbor-maple-river-stone-willow",
  passwordStrength: async (password: string): Promise<PasswordStrength> => {
    const accepted = password.length >= 12 || password.split("-").length >= 6;
    return {
      score: accepted ? 3 : 1,
      label: accepted ? "Strong" : "Weak",
      accepted,
      message: accepted ? "This Master Password meets Ahiram requirements." : "Use at least 12 characters or a 6-word passphrase.",
    };
  },
  totp: async (): Promise<TotpCode> => ({
    code: "482193",
    period: 30,
    remaining: 18,
  }),
  copyGenerated: async () => undefined,
  previewImport: async (): Promise<ImportPreview> => demoApi.previewSampleImport(),
  previewSampleImport: async (): Promise<ImportPreview> => ({
    import_id: "demo-import",
    format: "chrome_edge",
    total: 4,
    importable: 4,
    skipped: 0,
    duplicates: [{ title: "GitHub", username: "octocat", url: "https://github.com/login" }],
    sample_titles: ["GitHub", "Figma", "Notion", "Linear"],
    source_path: "C:\\Users\\Ada\\Downloads\\Chrome Passwords.csv",
  }),
  commitImport: async (_importId: string, _policy: DuplicatePolicy): Promise<ImportCommitResult> => ({
    imported: 3,
    skipped: 1,
    overwritten: 0,
    source_path: "C:\\Users\\Ada\\Downloads\\Chrome Passwords.csv",
    plaintext_csv_warning:
      "The CSV file on disk still contains unencrypted passwords. Delete it now if you no longer need it. Deleting a file on an SSD does not guarantee forensic erasure.",
  }),
  deleteImportCsv: async () => undefined,
  changeMasterPassword: async () => undefined,
  watchtower: async (): Promise<WatchtowerReport> => {
    const items = records.map(summary);
    return {
      weak: items.filter((i) => i.id === "3" || i.id === "5"),
      short: items.filter((i) => i.id === "3" || i.id === "4" || i.id === "5"),
      reused: [{ count: 2, items: items.filter((i) => i.id === "3" || i.id === "5") }],
      missing_totp: items.filter((i) => ["2", "3", "4", "5"].includes(i.id)),
    };
  },
  getSettings: async () => settings,
  updateSettings: async (next: AppSettings) => {
    settings = next;
    return settings;
  },
  createBackup: async (): Promise<BackupInfo> => ({
    path: "backup.db",
    file_name: "strongbox-backup-demo.db",
    created_at: now,
    size_bytes: 24576,
  }),
  listBackups: async (): Promise<BackupInfo[]> => [
    { path: "backup.db", file_name: "strongbox-backup-demo.db", created_at: now, size_bytes: 24576 },
  ],
  createSecondaryBackup: async () => demoApi.createBackup(),
  backupHealth: async (): Promise<BackupHealth> => ({
    newest_backup_at: now,
    newest_age_days: 0,
    stale: false,
    primary_missing: false,
    secondary_configured: true,
    secondary_missing: false,
    secondary_reminder: true,
    pending_verify: false,
    warnings: ["Monthly reminder: update the secondary unplugged backup drive."],
  }),
  refreshBackupsAfterPasswordChange: async () => demoApi.createBackup(),
  exportEncrypted: async (path: string) => ({ path, encrypted: true, warning: "Encrypted demo export." }),
  exportPlaintextCsv: async (path: string) => ({
    path, encrypted: false, warning: "This CSV is unencrypted.", damaged_items: [], skipped_items: [], needs_skip_confirmation: false,
  }),
  importEncryptedArchive: async () => demoApi.status(),
  restoreBackup: async () => undefined,
  restoreFromBackup: async () => demoApi.status(),
  saveEmergencyKit: async (path: string) => ({ path, warning: null }),
  viewEmergencyKit: async () => ({
    vault_id: "A3-DEMO01",
    secret_key: "A3-DEMO-SECRET-KEY-VALUE",
    created_at: "2026-12-21 00:00 UTC",
    saved_path: null,
  }),
  emergencyKitCloudWarning: async () => null,
  deleteEmergencyKit: async () => undefined,
  openEmergencyKit: async () => "kit.pdf",
  seedDemoItems: async () => 0,
};

import { invoke } from "@tauri-apps/api/core";
import type {
  AppSettings,
  BackupHealth,
  BackupInfo,
  CreateVaultResult,
  ExportResult,
  DuplicatePolicy,
  GeneratorOptions,
  HelloStatus,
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
import { demoApi } from "./demo";

export function isTauri(): boolean {
  return typeof window !== "undefined" && "__TAURI_INTERNALS__" in window;
}

export function isDemoPreview(): boolean {
  return !isTauri() && typeof window !== "undefined" && new URLSearchParams(window.location.search).has("demo");
}

const native = {
  status: () => invoke<VaultStatus>("vault_status"),
  createVault: (masterPassword: string) =>
    invoke<CreateVaultResult>("create_vault", { masterPassword }),
  unlock: (masterPassword: string, secretKey?: string) =>
    invoke<VaultStatus>("unlock_vault", { masterPassword, secretKey: secretKey || null }),
  unlockHello: () => invoke<VaultStatus>("unlock_hello"),
  lock: () => invoke<void>("lock_vault"),
  touch: () => invoke<void>("touch_activity"),
  storedSecretKeyAvailable: () => invoke<boolean>("stored_secret_key_available"),
  listItems: (opts: {
    query?: string;
    category?: string;
    tag?: string;
    favoritesOnly?: boolean;
  }) =>
    invoke<ItemSummary[]>("list_items", {
      query: opts.query ?? null,
      category: opts.category ?? null,
      tag: opts.tag ?? null,
      favoritesOnly: opts.favoritesOnly ?? false,
    }),
  listTags: () => invoke<string[]>("list_tags"),
  getItemDetail: (id: string) => invoke<ItemDetailView>("get_item_detail", { id }),
  getItemForEdit: (id: string) => invoke<VaultItem>("get_item_for_edit", { id }),
  revealSecret: (id: string, field: string) => invoke<string>("reveal_secret", { id, field }),
  copySecret: (itemId: string, field: string) =>
    invoke<void>("copy_secret_to_clipboard", { itemId, field }),
  saveItem: (item: VaultItem) => invoke<ItemDetailView>("save_item", { item }),
  deleteItem: (id: string) => invoke<void>("delete_item", { id }),
  listTrash: () => invoke<ItemSummary[]>("list_trash"),
  restoreItem: (id: string) => invoke<void>("restore_item", { id }),
  toggleFavorite: (id: string) => invoke<ItemDetailView>("toggle_favorite", { id }),
  generate: (options: GeneratorOptions) => invoke<string>("generate_secret", { options }),
  generateDiceware: () => invoke<string>("generate_diceware"),
  passwordStrength: (password: string) => invoke<PasswordStrength>("password_strength", { password }),
  totp: (id: string) => invoke<TotpCode>("totp_code", { id }),
  copyGenerated: (value: string) => invoke<void>("copy_generated_secret", { value }),
  previewImport: (path: string) => invoke<ImportPreview>("preview_import", { path }),
  previewSampleImport: () => invoke<ImportPreview>("preview_sample_import"),
  commitImport: (importId: string, policy: DuplicatePolicy) =>
    invoke<ImportCommitResult>("commit_import", { importId, policy }),
  deleteImportCsv: (path: string) => invoke<void>("delete_import_csv", { path }),
  changeMasterPassword: (currentPassword: string, newPassword: string, secretKey?: string) =>
    invoke<void>("change_master_password", {
      currentPassword,
      newPassword,
      secretKey: secretKey || null,
    }),
  watchtower: () => invoke<WatchtowerReport>("watchtower_report"),
  getSettings: () => invoke<AppSettings>("get_settings"),
  updateSettings: (settings: AppSettings) => invoke<AppSettings>("update_settings", { settings }),
  helloStatus: () => invoke<HelloStatus>("hello_status"),
  enableHello: () => invoke<HelloStatus>("enable_hello"),
  createBackup: (destination?: string) =>
    invoke<BackupInfo>("create_backup", { destination: destination ?? null }),
  createSecondaryBackup: () => invoke<BackupInfo>("create_secondary_backup"),
  listBackups: () => invoke<BackupInfo[]>("list_backups"),
  backupHealth: () => invoke<BackupHealth>("backup_health"),
  refreshBackupsAfterPasswordChange: () => invoke<BackupInfo>("refresh_backups_after_password_change"),
  restoreBackup: (path: string) => invoke<void>("restore_backup", { path }),
  restoreFromBackup: (path: string, masterPassword: string, secretKey: string) =>
    invoke<VaultStatus>("restore_from_backup", { path, masterPassword, secretKey }),
  exportEncrypted: (path: string) => invoke<ExportResult>("export_encrypted", { path }),
  exportPlaintextCsv: (path: string) => invoke<ExportResult>("export_plaintext_csv", { path }),
  importEncryptedArchive: (path: string, masterPassword: string, secretKey: string) =>
    invoke<VaultStatus>("import_encrypted_archive", { path, masterPassword, secretKey }),
  saveEmergencyKit: (secretKey: string) => invoke<string>("save_emergency_kit", { secretKey }),
  deleteEmergencyKit: () => invoke<void>("delete_emergency_kit"),
  openEmergencyKit: () => invoke<string>("open_emergency_kit"),
  seedDemoItems: () => invoke<number>("seed_demo_items"),
};

export const api = new Proxy(native, {
  get(target, prop, receiver) {
    if (isDemoPreview() && prop in demoApi) {
      return (demoApi as Record<string | symbol, unknown>)[prop];
    }
    return Reflect.get(target, prop, receiver);
  },
}) as typeof native;

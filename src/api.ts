import { invoke } from "@tauri-apps/api/core";
import type {
  AppSettings,
  BackupHealth,
  BackupInfo,
  AssistantActivity,
  AssistantRequest,
  AssistantSettings,
  CreateVaultResult,
  EmergencyKitSaveResult,
  EmergencyKitView,
  ExportResult,
  FolderView,
  HelloStatus,
  StickChoice, StickStatus,
  DuplicatePolicy,
  GeneratorOptions,
  ImportCommitResult,
  ImportPreview,
  ItemDetailView,
  ItemEditView,
  ItemSecretPatch,
  PasswordStrength,
  ItemSummary,
  TotpCode,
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
  lock: () => invoke<void>("lock_vault"),
  helloStatus: () => invoke<HelloStatus>("hello_status"),
  helloTurnOn: (masterPassword: string) => invoke<void>("hello_turn_on", { masterPassword }),
  helloTurnOff: () => invoke<void>("hello_turn_off"),
  stickList: () => invoke<StickChoice[]>("stick_list"),
  stickStatus: () => invoke<StickStatus>("stick_status"),
  stickTurnOn: (masterPassword: string, stickRoot: string) => invoke<void>("stick_turn_on", { masterPassword, stickRoot }),
  stickTurnOff: () => invoke<void>("stick_turn_off"),
  stickUnlock: () => invoke<VaultStatus>("stick_unlock"),
  helloUnlock: () => invoke<VaultStatus>("hello_unlock"),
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
  getItemForEdit: (id: string) => invoke<ItemEditView>("get_item_for_edit", { id }),
  saveItemEdit: (item: ItemEditView, secrets: ItemSecretPatch) =>
    invoke<ItemDetailView>("save_item_edit", { item, secrets }),
  revealSecret: (id: string, field: string) => invoke<string>("reveal_secret", { id, field }),
  copySecret: (itemId: string, field: string) =>
    invoke<void>("copy_secret_to_clipboard", { itemId, field }),
  deleteItem: (id: string) => invoke<void>("delete_item", { id }),
  listTrash: () => invoke<ItemSummary[]>("list_trash"),
  restoreItem: (id: string) => invoke<void>("restore_item", { id }),
  toggleFavorite: (id: string) => invoke<ItemDetailView>("toggle_favorite", { id }),
  setGroup: (ids: string[], group: string) => invoke<void>("set_group", { ids, group }),
  generate: (options: GeneratorOptions) => invoke<string>("generate_secret", { options }),
  generateDiceware: () => invoke<string>("generate_diceware"),
  passwordStrength: (password: string) => invoke<PasswordStrength>("password_strength", { password }),
  totp: (id: string) => invoke<TotpCode>("totp_code", { id }),
  copyGenerated: (value: string) => invoke<void>("copy_generated_secret", { value }),
  previewImport: (path: string) => invoke<ImportPreview>("preview_import", { path }),
  previewSampleImport: () => invoke<ImportPreview>("preview_sample_import"),
  commitImport: (importId: string, policy: DuplicatePolicy) =>
    invoke<ImportCommitResult>("commit_import", { importId, policy }),
  readCodesFile: (path: string) => invoke<{ codes: string[]; about: string }>("read_codes_file", { path }),
  deleteCodesFile: (path: string) => invoke<void>("delete_codes_file", { path }),
  deleteImportCsv: (path: string) => invoke<void>("delete_import_csv", { path }),
  changeMasterPassword: (currentPassword: string, newPassword: string, secretKey?: string, rotateVaultKey?: boolean) =>
    invoke<void>("change_master_password", {
      currentPassword,
      newPassword,
      secretKey: secretKey || null,
      rotateVaultKey: rotateVaultKey ?? false,
    }),
  watchtower: () => invoke<WatchtowerReport>("watchtower_report"),
  getSettings: () => invoke<AppSettings>("get_settings"),
  updateSettings: (settings: AppSettings) => invoke<AppSettings>("update_settings", { settings }),
  createBackup: (destination?: string) =>
    invoke<BackupInfo>("create_backup", { destination: destination ?? null }),
  createSecondaryBackup: () => invoke<BackupInfo>("create_secondary_backup"),
  listBackups: () => invoke<BackupInfo[]>("list_backups"),
  backupHealth: () => invoke<BackupHealth>("backup_health"),
  refreshBackupsAfterPasswordChange: () => invoke<BackupInfo>("refresh_backups_after_password_change"),
  restoreFromBackup: (path: string, masterPassword: string, secretKey: string) =>
    invoke<VaultStatus>("restore_from_backup", { path, masterPassword, secretKey }),
  exportEncrypted: (path: string) => invoke<ExportResult>("export_encrypted", { path }),
  exportPlaintextCsv: (path: string, skipDamaged?: boolean) =>
    invoke<ExportResult>("export_plaintext_csv", { path, skipDamaged: skipDamaged ?? false }),
  saveEmergencyKit: (path: string, secretKey?: string, masterPassword?: string) =>
    invoke<EmergencyKitSaveResult>("save_emergency_kit", {
      path,
      secretKey: secretKey || null,
      masterPassword: masterPassword || null,
    }),
  viewEmergencyKit: (masterPassword: string) => invoke<EmergencyKitView>("view_emergency_kit", { masterPassword }),
  emergencyKitCloudWarning: (path: string) => invoke<string | null>("emergency_kit_cloud_warning", { path }),
  deleteEmergencyKit: () => invoke<void>("delete_emergency_kit"),
  openEmergencyKit: (masterPassword?: string) => invoke<string>("open_emergency_kit", { masterPassword: masterPassword || null }),
  listFolder: (path: string | null, extensions: string[]) => invoke<FolderView>("list_folder", { path, extensions }),
  pathKind: (path: string) => invoke<"none" | "file" | "folder">("path_kind", { path }),
  quit: () => invoke<void>("quit_app"),
  chromeStatus: () => invoke<{ connected: boolean; waiting: boolean; folder: string }>("chrome_status"),
  connectChrome: () => invoke<string>("connect_chrome"),
  assistantSettings: () => invoke<AssistantSettings>("assistant_settings"),
  setAssistant: (kind: "login" | "signup" | "card", on: boolean) => invoke<void>("set_assistant", { kind, on }),
  setAssistantWhere: (inChat: boolean) => invoke<void>("set_assistant_where", { inChat }),
  setAway: (hours: number) => invoke<void>("set_away", { hours }),
  assistantActivity: () => invoke<AssistantActivity[]>("assistant_activity"),
  assistantRequest: () => invoke<AssistantRequest | null>("assistant_request"),
  assistantAnswer: (id: number, item: string | null, username: string | null) => invoke<void>("assistant_answer", { id, item, username }),
  disconnectChrome: () => invoke<void>("disconnect_chrome"),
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

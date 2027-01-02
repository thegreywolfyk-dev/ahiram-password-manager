import { Fragment, useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { listen } from "@tauri-apps/api/event";
import { getCurrentWindow } from "@tauri-apps/api/window";
import { confirm as confirmDialog, open, save } from "./dialogs";
import { closeDialogs, request } from "./dialogState";
import { Dialog, DialogHost } from "./DialogHost";
import { Check, NumberField, PasswordField, Select, TitleBar } from "./ui";
import { api, isDemoPreview, isTauri } from "./api";
import { accountsFor, readCodes, writeCodes } from "./codes";
import { AssistantPane } from "./AssistantPane";
import { automatic, BUILT_IN, groupOf, grouped, OTHER } from "./groups";
import { CategoryIcon, IconImport, IconLock, IconMoon, IconPlus, IconSearch, IconSettings, IconShield, IconSpark, IconStar, IconSun, IconTag, IconTrash, IconVault, IconAssistant, Logo } from "./icons";
import {
  type AssistantRequest,
  type AppSettings,
  type BackupHealth,
  type BackupInfo,
  type Category,
  type CreateVaultResult,
  type DuplicatePolicy,
  type GeneratorOptions,
  type HelloStatus,
  type StickChoice, StickStatus,
  type ImportPreview,
  type ItemDetailView,
  type ItemEditView,
  type ItemSecretPatch,
  type ItemSummary,
  type PasswordStrength,
  type SidebarView,
  type ThemeName,
  type TotpCode,
  type VaultStatus,
  type WatchtowerReport,
} from "./types";

const CATEGORY_LABEL: Record<Category, string> = {
  login: "Logins",
  card: "Payment Cards",
  api_key: "API Keys & Licenses",
  note: "Secure Notes",
  codes: "Backup Codes",
};
const ONE_OF: Record<Category, string> = {
  login: "login",
  card: "card",
  api_key: "key or license",
  note: "secure note",
  codes: "backup codes",
};

function loadTheme(): ThemeName {
  const stored = localStorage.getItem("strongbox-theme");
  if (stored === "dark" || stored === "light") return stored;
  return "light";
}

export default function App() {
  const [ready, setReady] = useState(false);
  const [desktop, setDesktop] = useState(true);
  const [status, setStatus] = useState<VaultStatus | null>(null);
  const [error, setError] = useState("");
  const [restoreError, setRestoreError] = useState("");
  const [locks, setLocks] = useState(0);
  const [theme, setTheme] = useState<ThemeName>(loadTheme);

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    localStorage.setItem("strongbox-theme", theme);
  }, [theme]);

  // A new unlock page after every lock, so a half-typed Master Password is not left in its box.
  useEffect(() => {
    if (!isTauri()) return;
    const unlisten = listen("vault-locked", () => setLocks((n) => n + 1));
    return () => { void unlisten.then((stop) => stop()); };
  }, []);

  // The browser part of the window has its own right-click menu. Ahiram does not use it.
  useEffect(() => {
    const block = (event: MouseEvent) => event.preventDefault();
    window.addEventListener("contextmenu", block);
    return () => window.removeEventListener("contextmenu", block);
  }, []);

  const refreshStatus = useCallback(async () => {
    const next = await api.status();
    setStatus(next);
    return next;
  }, []);

  useEffect(() => {
    if (!isTauri() && !isDemoPreview()) {
      setDesktop(false);
      setReady(true);
      return;
    }
    refreshStatus()
      .catch((e) => setError(String(e)))
      .finally(() => setReady(true));
  }, [refreshStatus]);

  const bannerText = status?.test_version_banner_text || "Test version: don't store real passwords";
  const showBanner = status ? status.test_version_banner : true;
  const banner = showBanner ? (
    <div className="test-banner" role="status">{bannerText}</div>
  ) : null;

  const frame = (content: ReactNode) => (
    <div className="app-frame"><TitleBar>{banner}</TitleBar>{content}<DialogHost /></div>
  );

  if (!ready) return frame(<div className="center-screen">Opening Ahiram…</div>);
  if (!desktop) {
    return frame(
      <div className="center-screen">
        <div className="auth-card">
          <Brand />
          <h1>Open the desktop app</h1>
          <p className="muted">Launch Ahiram with <code>npm run tauri dev</code> or the installed program. This page is not a website.</p>
        </div>
      </div>,
    );
  }
  if (!status) {
    return frame(<div className="center-screen">{error || "Could not read vault status."}</div>);
  }
  if (!status.initialized) {
    return frame(<SetupScreen onDone={refreshStatus} />);
  }
  if (status.locked) {
    return frame(<UnlockScreen key={locks} status={status} restoreError={restoreError} onUnlocked={async () => { setRestoreError(""); return refreshStatus(); }} />);
  }
  return frame(<VaultApp status={status} onLocked={refreshStatus} onRestoreFailed={async (reason) => { setRestoreError(reason); return refreshStatus(); }} theme={theme} onTheme={setTheme} />);
}

function Brand({ note }: { note?: string }) {
  return (
    <div className="brand">
      <Logo />
      <div>
        <strong>Ahiram</strong>
        {note && <span>{note}</span>}
      </div>
    </div>
  );
}

function SetupScreen({ onDone }: { onDone: () => Promise<VaultStatus> }) {
  const [show, setShow] = useState(false);
  const [password, setPassword] = useState("");
  const [confirm, setConfirm] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [created, setCreated] = useState<CreateVaultResult | null>(null);
  const [kitPath, setKitPath] = useState("");
  const [savedKit, setSavedKit] = useState(false);
  const [strength, setStrength] = useState<PasswordStrength | null>(null);
  const [restoring, setRestoring] = useState(false);

  useEffect(() => {
    if (!password) {
      setStrength(null);
      return;
    }
    api.passwordStrength(password).then(setStrength).catch(() => setStrength(null));
  }, [password]);

  if (restoring) {
    return <RestoreScreen onCancel={() => setRestoring(false)} onDone={onDone} />;
  }

  async function fillDiceware() {
    const phrase = await api.generateDiceware();
    setPassword(phrase);
    setConfirm(phrase);
    setShow(true);
  }

  async function submit() {
    setError("");
    const checked = await api.passwordStrength(password);
    if (!checked.accepted) {
      setError(checked.message);
      return;
    }
    if (password !== confirm) {
      setError("The Master Password confirmation does not match.");
      return;
    }
    setBusy(true);
    try {
      setCreated(await api.createVault(password));
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

  async function saveKit() {
    if (!created) return;
    try {
      if (!isTauri()) return;
      const path = await save({
        defaultPath: "Ahiram-Emergency-Kit.pdf",
        filters: [{ name: "PDF", extensions: ["pdf"] }],
      });
      if (!path) return;
      const warning = await api.emergencyKitCloudWarning(path);
      if (warning && !(await confirmDialog(warning))) return;
      const saved = await api.saveEmergencyKit(path, created.secret_key);
      setKitPath(saved.path);
      if (saved.warning) setError(saved.warning);
    } catch (e) {
      setError(String(e));
    }
  }

  if (created) {
    return (
      <div className="center-screen">
        <div className="auth-card wide">
          <Brand note="Emergency Kit" />
          <h1>Save your Secret Key</h1>
          <p className="muted">Print this Secret Key and keep it offline with your Emergency Kit. You need it with your Master Password to restore the vault on a new PC.</p>
          <div className="notice"><strong>If you lose both the Master Password and this Secret Key, the vault is permanently unrecoverable.</strong> Ahiram cannot reset it.</div>
          <div className="secret-key">{created.secret_key}</div>
          <p className="muted">Vault ID: {created.vault_id}</p>
          <p className="muted">Ahiram does not leave a plaintext Emergency Kit on disk unless you save or print one. After printing, delete the file.</p>
          {kitPath && <p className="muted">Saved as one PDF:<br />{kitPath}</p>}
          <p className="muted">Do not save the Emergency Kit in OneDrive, Dropbox, Google Drive, or a synced Documents folder.</p>
          {error && <div className="error">{error}</div>}
          <Check label="I have saved my Secret Key and Emergency Kit offline." checked={savedKit} onChange={setSavedKit} />
          <div className="row">
            <button className="ghost" onClick={saveKit}>Save Emergency Kit</button>
            <button className="ghost" disabled={!kitPath} onClick={() => api.openEmergencyKit()}>Open kit to print</button>
            <button className="ghost" disabled={!kitPath} onClick={() => api.deleteEmergencyKit().then(() => setKitPath(""))}>Delete kit file</button>
            <button disabled={!savedKit} onClick={() => onDone()}>Open vault</button>
          </div>
        </div>
      </div>
    );
  }

  return (
    <div className="center-screen">
      <div className="auth-card">
        <Brand note="Private and offline" />
        <h1>Create your vault</h1>
        <p className="muted">Your Master Password never leaves this PC. Ahiram also generates a Secret Key for the Emergency Kit. Everything stays offline.</p>
        <PasswordField label="Master Password" value={password} onChange={setPassword} show={show} onShow={setShow} />
        <StrengthMeter strength={strength} />
        <button className="ghost" type="button" onClick={fillDiceware}>Generate 6-word passphrase</button>
        <PasswordField label="Confirm Master Password" value={confirm} onChange={setConfirm} show={show} onShow={setShow} />
        {error && <div className="error">{error}</div>}
        <button disabled={busy} onClick={submit}>{busy ? "Creating vault…" : "Create vault"}</button>
        <button className="ghost" type="button" onClick={() => setRestoring(true)}>Restore from backup</button>
      </div>
    </div>
  );
}

function RestoreScreen({ onCancel, onDone, onFailed }: { onCancel: () => void; onDone: () => Promise<VaultStatus>; onFailed?: (reason: string) => Promise<VaultStatus> | void }) {
  const [show, setShow] = useState(false);
  const [path, setPath] = useState("");
  const [password, setPassword] = useState("");
  const [secretKey, setSecretKey] = useState("");
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [safetyCopy, setSafetyCopy] = useState("");

  async function pickBackup() {
    setError("");
    if (!isTauri()) {
      setPath("C:\\Users\\Ada\\Documents\\strongbox-backup-demo.db");
      return;
    }
    const chosen = await open({
      multiple: false,
      filters: [{ name: "Ahiram backup or encrypted export", extensions: ["db", "sbx"] }],
    });
    if (typeof chosen === "string") setPath(chosen);
  }

  async function submit() {
    setError("");
    if (!path) {
      setError("Choose a backup file first.");
      return;
    }
    if (!secretKey.trim() || !password) {
      setError("Secret Key and Master Password are required to open the backup.");
      return;
    }
    const confirmed = await confirmDialog("Restore this backup onto this PC? Ahiram checks the Secret Key and Master Password before writing the vault.");
    if (!confirmed) return;
    setBusy(true);
    try {
      const restored = await api.restoreFromBackup(path, password, secretKey);
      if (restored.restore_safety_copy) {
        setSafetyCopy(restored.restore_safety_copy);
        return;
      }
      await onDone();
    } catch (e) {
      const reason = e instanceof Error ? e.message : String(e);
      setError(reason);
      if (onFailed) await onFailed(reason);
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="center-screen">
      <div className="auth-card">
        <Brand note="Restore on this PC" />
        <h1>Restore from backup</h1>
        <p className="muted">Choose a .db backup or a .sbx encrypted export, then enter the Secret Key from your Emergency Kit and the Master Password. Ahiram checks that they open the file before saving the Secret Key on this PC.</p>
        <button className="ghost" type="button" onClick={pickBackup}>{path ? "Choose a different backup" : "Choose backup file"}</button>
        {path && <p className="muted path">{path}</p>}
        <label>Secret Key
          <input value={secretKey} onChange={(e) => setSecretKey(e.target.value)} placeholder="A3-XXXXXX-XXXXXX-…" />
        </label>
        <PasswordField label="Master Password" value={password} onChange={setPassword} show={show} onShow={setShow} />
        {error && <div className="error">{error}</div>}
        {safetyCopy && (
          <div className="notice">
            Restore finished. The previous vault safety copy is at {safetyCopy}.
            <button type="button" onClick={() => onDone()}>Continue</button>
          </div>
        )}
        {!safetyCopy && <button disabled={busy} onClick={submit}>{busy ? "Restoring…" : "Restore vault"}</button>}
        <button className="ghost" type="button" onClick={() => { if (safetyCopy) { void onDone(); } else { onCancel(); } }}>Back</button>
      </div>
    </div>
  );
}

function UnlockScreen({ status, restoreError, onUnlocked }: { status: VaultStatus; restoreError?: string; onUnlocked: () => Promise<VaultStatus> }) {
  const [show, setShow] = useState(false);
  const [password, setPassword] = useState("");
  const [secretKey, setSecretKey] = useState("");
  const [needSecret, setNeedSecret] = useState(false);
  const [differentSecret, setDifferentSecret] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const [restoring, setRestoring] = useState(false);
  const passwordDue = status.hello_requires_master_password;
  const withHello = status.hello_enabled && !passwordDue;
  const withStick = !!status.stick_enabled && !passwordDue;
  const unlockRef = useRef<(way?: "hello" | "stick") => Promise<void>>(async () => undefined);

  // Ahiram sends this only for a stick that was out before, so a lock with the stick still in stays locked.
  useEffect(() => {
    if (!withStick || restoring || !isTauri()) return;
    const unlisten = listen("stick-plugged-in", () => { void unlockRef.current("stick"); });
    return () => { void unlisten.then((stop) => stop()); };
  }, [withStick, restoring]);

  useEffect(() => {
    api.storedSecretKeyAvailable().then((ok) => setNeedSecret(!ok)).catch(() => setNeedSecret(true));
  }, []);

  if (restoring) {
    return <RestoreScreen onCancel={() => setRestoring(false)} onDone={onUnlocked} />;
  }

  const showSecret = needSecret || differentSecret;

  async function unlock(way?: "hello" | "stick") {
    if (busy) return;
    setBusy(true);
    setError("");
    try {
      if (way === "hello") await api.helloUnlock();
      else if (way === "stick") await api.stickUnlock();
      else await api.unlock(password, showSecret ? secretKey : undefined);
      await onUnlocked();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

  unlockRef.current = unlock;

  return (
    <div className="center-screen">
      <div className="auth-card">
        <Brand note={status.vault_id ? `Vault ${status.vault_id}` : "Private and offline"} />
        <h1>Unlock vault</h1>
        <PasswordField label="Master Password" value={password} onChange={setPassword} show={show} onShow={setShow} autoFocus onKeyDown={(e) => e.key === "Enter" && unlock()} />
        {showSecret && (
          <label>Secret Key
            <input value={secretKey} onChange={(e) => setSecretKey(e.target.value)} placeholder="A3-XXXXXX-XXXXXX-…" />
          </label>
        )}
        {!needSecret && !differentSecret && (
          <button className="ghost" type="button" onClick={() => setDifferentSecret(true)}>Use a different Secret Key</button>
        )}
        {status.restore_recovery_notice && <div className="notice">{status.restore_recovery_notice}</div>}
        {restoreError && <div className="error">{restoreError}</div>}
        {error && <div className="error">{error}</div>}
        {passwordDue && <p className="muted">Ahiram asks for your Master Password every two weeks, so that you don't forget it. After that, {[status.hello_enabled && "Windows Hello", status.stick_enabled && "your USB stick"].filter(Boolean).join(" or ")} opens it again.</p>}
        <button disabled={busy} onClick={() => unlock()}>{busy ? "Unlocking…" : "Unlock"}</button>
        {withStick && <button className="ghost" type="button" disabled={busy} onClick={() => unlock("stick")}>Use USB stick</button>}
        {withHello && <button className="ghost" type="button" disabled={busy} onClick={() => unlock("hello")}>Use face, fingerprint or PIN</button>}
        {withStick && <p className="muted">Plug in your USB stick to open Ahiram. If it's already in, press "Use USB stick".</p>}
        <button className="ghost" type="button" onClick={() => setRestoring(true)}>Restore from backup</button>
        <button className="quiet" type="button" onClick={() => api.quit()}>Quit Ahiram</button>
      </div>
    </div>
  );
}

function VaultApp({
  status, onLocked, onRestoreFailed, theme, onTheme,
}: {
  status: VaultStatus;
  onLocked: () => Promise<VaultStatus>;
  onRestoreFailed: (reason: string) => Promise<VaultStatus>;
  theme: ThemeName;
  onTheme: (theme: ThemeName) => void;
}) {
  const [view, setView] = useState<SidebarView>({ kind: "all" });
  const [query, setQuery] = useState("");
  const [items, setItems] = useState<ItemSummary[]>([]);
  const [allItems, setAllItems] = useState<ItemSummary[]>([]);
  const [tags, setTags] = useState<string[]>([]);
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [selected, setSelected] = useState<ItemDetailView | null>(null);
  const [editing, setEditing] = useState<ItemEditView | null>(null);
  const [showImport, setShowImport] = useState(false);
  const [showGenerator, setShowGenerator] = useState(false);
  const [showQuickSearch, setShowQuickSearch] = useState(false);
  const [restoring, setRestoring] = useState(false);
  const [totpEnabled, setTotpEnabled] = useState(false);
  const [formNo, setFormNo] = useState(0); // a new number gives a fresh form
  const [file, setFile] = useState<{ path: string; about: string; codes: string } | null>(null);
  const [group, setGroup] = useState("");
  // The group being made or changed. "" is a new one, which may start with one login in it.
  const [groupEdit, setGroupEdit] = useState<{ name: string; start?: string } | null>(null);
  const [toast, setToast] = useState("");
  const [health, setHealth] = useState<BackupHealth | null>(null);
  const searchRef = useRef<HTMLInputElement>(null);
  const typed = useRef(false);

  // Locking must not leave a question from the open vault on screen.
  useEffect(() => closeDialogs, []);

  /** Every way out of the item form goes through here, so typed work is never lost by a stray click. */
  async function leaveEditor() {
    if (editing && typed.current && !(await confirmDialog("Leave this item without saving? What you typed will be lost.", { okLabel: "Leave", danger: true }))) return false;
    typed.current = false;
    setEditing(null);
    return true;
  }
  async function go(next: SidebarView) {
    if (await leaveEditor()) setView(next);
  }
  async function newItem(category: Category) {
    if (!(await leaveEditor())) return;
    setFile(null);
    setFormNo((n) => n + 1);
    setEditing(emptyEdit(category));
  }
  /** Reads a downloaded list of backup codes and opens the form with them, for a last look before saving. */
  async function importCodes() {
    if (!(await leaveEditor())) return;
    const path = await open({ title: "Choose the file with your backup codes", filters: [{ name: "Backup codes", extensions: ["txt", "csv", "md", "json", "text"] }] });
    if (!path) return;
    try {
      const { codes, about } = await api.readCodesFile(path);
      const { sure } = accountsFor(about, allItems.filter((i) => i.category === "login"));
      setFile({ path, about, codes: codes.join("\n") });
      setFormNo((n) => n + 1);
      typed.current = true;
      setEditing({ ...emptyEdit("codes"), ...(sure && accountFields(sure)) });
    } catch (e) {
      await request({ kind: "ask", message: String(e), okOnly: true });
    }
  }

  const refresh = useCallback(async () => {
    const everything = await api.listItems({});
    setAllItems(everything);
    setTags(await api.listTags());
    setTotpEnabled((await api.getSettings()).totp_enabled);
    setHealth(await api.backupHealth());
    if (view.kind === "watchtower" || view.kind === "settings") {
      return;
    }
    const list = await api.listItems({
      query,
      category: view.kind === "category" ? view.category : undefined,
      tag: view.kind === "tag" ? view.tag : undefined,
      favoritesOnly: view.kind === "favorites",
    });
    setItems(list);
    if (selectedId && !list.some((i) => i.id === selectedId)) {
      setSelectedId(list[0]?.id ?? null);
    } else if (!selectedId && list[0]) {
      setSelectedId(list[0].id);
    }
  }, [query, view, selectedId]);

  useEffect(() => {
    refresh().catch((e) => setToast(String(e)));
  }, [refresh]);

  useEffect(() => {
    if (!selectedId) {
      setSelected(null);
      return;
    }
    setSelected(null);
    api.getItemDetail(selectedId).then(setSelected).catch(() => setSelected(null));
  }, [selectedId]);

  useEffect(() => {
    const onActivity = () => { api.touch().catch(() => undefined); };
    const onKey = (event: KeyboardEvent) => {
      onActivity();
      if ((event.ctrlKey || event.metaKey) && event.key.toLowerCase() === "k") {
        event.preventDefault();
        setShowQuickSearch(true);
      }
      if (event.key === "Escape") setShowQuickSearch(false);
    };
    window.addEventListener("mousemove", onActivity);
    window.addEventListener("keydown", onKey);
    const unlistenLocked = isTauri() ? listen("vault-locked", () => { onLocked(); }) : Promise.resolve(() => undefined);
    const unlistenSearch = isTauri() ? listen("open-quick-search", () => { setShowQuickSearch(true); }) : Promise.resolve(() => undefined);
    return () => {
      window.removeEventListener("mousemove", onActivity);
      window.removeEventListener("keydown", onKey);
      unlistenLocked.then((fn) => fn());
      unlistenSearch.then((fn) => fn());
    };
  }, [onLocked]);

  function notify(message: string) {
    setToast(message);
    window.setTimeout(() => setToast(""), 2400);
  }

  async function lockNow() {
    await api.lock();
    await onLocked();
  }

  const groups = useMemo(() => view.kind === "category" && view.category === "login" ? grouped(items) : [], [view, items]);
  // A group can become empty, for example after a delete or while searching. Then show them all.
  const picked = groups.some(([name]) => name === group) ? group : "";
  const shown: [string, ItemSummary[]][] = groups.length > 1 ? groups.filter(([name]) => !picked || name === picked) : [["", items]];

  const viewTitle =
    view.kind === "all" ? "All Items"
      : view.kind === "favorites" ? "Favorites"
        : view.kind === "category" ? CATEGORY_LABEL[view.category]
          : view.kind === "tag" ? view.tag
            : "Items";

  if (restoring) {
    return (
      <RestoreScreen
        onCancel={() => setRestoring(false)}
        onDone={async () => {
          setRestoring(false);
          setView({ kind: "all" });
          setSelectedId(null);
          setSelected(null);
          const next = await onLocked();
          if (!next.locked) {
            const everything = await api.listItems({});
            setAllItems(everything);
            setItems(everything);
            setTags(await api.listTags());
            setTotpEnabled((await api.getSettings()).totp_enabled);
            setHealth(await api.backupHealth());
            setSelectedId(everything[0]?.id ?? null);
          }
          return next;
        }}
        onFailed={onRestoreFailed}
      />
    );
  }

  return (
    <>
      {health?.warnings?.length ? (
        <div className="backup-warnings" role="status">
          {health.warnings.map((warning) => <div key={warning} className="notice">{warning}</div>)}
        </div>
      ) : null}
    <div className="app-shell">
      <aside className="sidebar">
        <div className="sidebar-brand">
          <Brand note="Private and offline" />
          <button className="icon-btn" aria-label={theme === "light" ? "Use the dark theme" : "Use the light theme"} onClick={() => onTheme(theme === "light" ? "dark" : "light")}>
            {theme === "light" ? <IconMoon size={18} /> : <IconSun size={18} />}
          </button>
        </div>
        <div className="sidebar-actions">
          <button className="ghost" onClick={() => setShowImport(true)}><IconImport /> Import</button>
          <button className="ghost" aria-label="Quick Search" onClick={() => setShowQuickSearch(true)}><IconSearch /> Search</button>
        </div>
        <nav>
          <NavBtn active={view.kind === "all"} onClick={() => go({ kind: "all" })} icon={<IconVault />}>All Items</NavBtn>
          <NavBtn active={view.kind === "favorites"} onClick={() => go({ kind: "favorites" })} icon={<IconStar />}>Favorites</NavBtn>
          <div className="nav-label">Categories</div>
          {(Object.keys(CATEGORY_LABEL) as Category[]).map((category) => (
            <NavBtn
              key={category}
              active={view.kind === "category" && view.category === category}
              onClick={() => go({ kind: "category", category })}
              icon={<CategoryIcon category={category} />}
            >
              {CATEGORY_LABEL[category]}
            </NavBtn>
          ))}
          {tags.length > 0 && <div className="nav-label">Tags</div>}
          {tags.map((tag) => (
            <NavBtn key={tag} active={view.kind === "tag" && view.tag === tag} onClick={() => go({ kind: "tag", tag })} icon={<IconTag />}>
              {tag}
            </NavBtn>
          ))}
        </nav>
        <div className="sidebar-tools">
          <NavBtn active={view.kind === "watchtower"} onClick={() => go({ kind: "watchtower" })} icon={<IconShield />}>Watchtower</NavBtn>
          {isTauri() && <NavBtn active={view.kind === "assistant"} onClick={() => go({ kind: "assistant" })} icon={<IconAssistant />}>AI assistants</NavBtn>}
          <NavBtn active={false} onClick={() => setShowGenerator(true)} icon={<IconSpark />}>Password Generator</NavBtn>
          <NavBtn active={view.kind === "trash"} onClick={() => go({ kind: "trash" })} icon={<IconTrash />}>Trash</NavBtn>
          <NavBtn active={view.kind === "settings"} onClick={() => go({ kind: "settings" })} icon={<IconSettings />}>Settings / Backup</NavBtn>
          <button className="ghost" onClick={lockNow}><IconLock /> Lock</button>
        </div>
      </aside>

      {view.kind === "watchtower" ? (
        <WatchtowerPane onOpen={(id) => { setView({ kind: "all" }); setSelectedId(id); }} />
      ) : view.kind === "assistant" ? (
        <AssistantPane notify={notify} />
      ) : view.kind === "settings" ? (
        <SettingsPane status={status} notify={notify} onRestore={() => setRestoring(true)} />
      ) : view.kind === "trash" ? (
        <TrashPane notify={notify} onRestored={refresh} />
      ) : (
        <>
          <section className="list-pane">
            <div className="list-toolbar">
              <div className="list-heading">
                <h2>{viewTitle}</h2>
                <span className="muted">{items.length}</span>
              </div>
              {view.kind === "category" && <button onClick={() => newItem(view.category)}><IconPlus /> Add new {ONE_OF[view.category]}</button>}
              {view.kind === "category" && view.category === "codes" && <button className="ghost" onClick={importCodes}><IconImport /> Import from a file</button>}
              <div className="search-wrap">
                <IconSearch />
                <input
                  ref={searchRef}
                  className="search"
                  placeholder="Search titles, usernames, sites"
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                />
              </div>
              {groups.length > 0 && (
                <div className="row fill bottom">
                  <Select label="Group" value={picked} onChange={(name) => name === NEW_GROUP ? setGroupEdit({ name: "" }) : setGroup(name)} options={[["", "All groups"], ...groups.map(([name, list]): [string, string] => [name, `${name} (${list.length})`]), [NEW_GROUP, "New group…"]]} />
                  {picked && picked !== OTHER && <button className="ghost" onClick={() => setGroupEdit({ name: picked })}>Edit</button>}
                </div>
              )}
            </div>
            <div className="item-list">
              {allItems.length === 0 && (
                <div className="empty">
                  <p>This vault is empty. Import your passwords, or pick a category on the left to add one by hand.</p>
                  <button onClick={() => setShowImport(true)}>Import passwords</button>
                  <button className="ghost" onClick={() => api.seedDemoItems().then(() => refresh()).then(() => notify("Sample items added"))}>Load sample items</button>
                </div>
              )}
              {allItems.length > 0 && items.length === 0 && <div className="empty">No items in this view.</div>}
              {shown.map(([name, list]) => (
                <Fragment key={name}>
                  {name && <div className="group-label">{name}<span>{list.length}</span></div>}
                  {list.map((item) => (
                    <button
                      key={item.id}
                      className={`item-row ${selectedId === item.id ? "active" : ""}`}
                      onClick={async () => { if (await leaveEditor()) setSelectedId(item.id); }}
                    >
                      <div className="item-icon"><CategoryIcon category={item.category} /></div>
                      <div>
                        <div className="item-title">{item.title}{item.favorite ? <span className="fav">★</span> : null}</div>
                        <div className="item-sub">{item.unreadable ? (item.error || "Unreadable item") : (item.subtitle || CATEGORY_LABEL[item.category])}</div>
                      </div>
                      {item.unreadable ? <span className="muted">Error</span> : item.has_totp ? <span className="muted">2FA</span> : <span />}
                    </button>
                  ))}
                </Fragment>
              ))}
            </div>
          </section>
          <section className="detail-pane">
            {editing ? (
              <ItemEditor
                key={`${editing.id} ${formNo}`}
                item={editing}
                logins={allItems.filter((i) => i.category === "login" && !i.unreadable)}
                about={editing.id ? "" : file?.about ?? ""}
                codes={editing.id ? undefined : file?.codes}
                onDirty={() => { typed.current = true; }}
                onCancel={() => { typed.current = false; setEditing(null); }}
                onSaved={async (saved) => {
                  typed.current = false;
                  setEditing(null);
                  setSelectedId(saved.id);
                  setSelected(saved);
                  await refresh();
                  notify("Item saved");
                  if (!file) return;
                  setFile(null);
                  if (await confirmDialog("Your codes are saved. Delete the downloaded file? Anyone who opens it can read them.", { okLabel: "Delete the file", danger: true })) {
                    await api.deleteCodesFile(file.path).then(() => notify("File deleted")).catch((e) => notify(String(e)));
                  }
                }}
              />
            ) : selected ? (
              selected && items.find((i) => i.id === selected.id)?.unreadable ? (
                <div className="error">This item could not be read. Ahiram will not open it as a blank editable item.</div>
              ) : (
              <ItemDetail
                item={selected}
                totpEnabled={totpEnabled}
                group={(() => {
                  const summary = allItems.find((i) => i.id === selected.id);
                  if (selected.category !== "login" || !summary) return null;
                  const names = [...new Set([...BUILT_IN, ...allItems.flatMap((i) => i.group || [])])].sort((a, b) => a.localeCompare(b));
                  return (
                    <Select label="Group" value={summary.group ?? ""} options={[["", `Automatic (${automatic(summary)})`], ...names.map((name): [string, string] => [name, name]), [NEW_GROUP, "New group…"]]}
                      onChange={(name) => name === NEW_GROUP ? setGroupEdit({ name: "", start: selected.id }) : api.setGroup([selected.id], name).then(refresh).catch((e) => notify(String(e)))} />
                  );
                })()}
                related={selected.category === "codes" ? allItems.filter((i) => i.id === selected.linked) : allItems.filter((i) => i.category === "codes" && i.linked === selected.id)}
                onOpen={(item) => { setView({ kind: "category", category: item.category }); setSelectedId(item.id); }}
                notify={notify}
                onEdit={async () => {
                  if (items.find((i) => i.id === selected.id)?.unreadable) return;
                  setFile(null);
                  setEditing(await api.getItemForEdit(selected.id));
                }}
                onDeleted={async () => {
                  setSelectedId(null);
                  await refresh();
                }}
                onChanged={async () => {
                  const fresh = await api.getItemDetail(selected.id);
                  setSelected(fresh);
                  await refresh();
                }}
              />
              )
            ) : (
              <div className="empty detail-empty">Select an item to see it here.</div>
            )}
          </section>
        </>
      )}

      {showImport && (
        <ImportModal
          onClose={() => setShowImport(false)}
          onImported={async (message) => {
            setShowImport(false);
            await refresh();
            notify(message);
          }}
        />
      )}
      {groupEdit && (
        <GroupModal
          name={groupEdit.name}
          start={groupEdit.start}
          logins={allItems.filter((i) => i.category === "login" && !i.unreadable)}
          onClose={() => setGroupEdit(null)}
          onDone={async (name, message) => { setGroupEdit(null); await refresh(); setGroup(name); notify(message); }}
        />
      )}
      {showGenerator && <GeneratorModal onClose={() => setShowGenerator(false)} notify={notify} />}
      {showQuickSearch && (
        <QuickSearchOverlay
          items={allItems}
          onClose={() => setShowQuickSearch(false)}
          onOpen={async (id) => {
            setShowQuickSearch(false);
            if (!(await leaveEditor())) return;
            setView({ kind: "all" });
            setSelectedId(id);
          }}
          notify={notify}
        />
      )}
      {isTauri() && <AssistantAsks notify={notify} />}
      <div className="toast-area" role="status">{toast && <div className="toast">{toast}</div>}</div>
    </div>
    </>
  );
}

/** The assistant asks for a sign-in or a card. Nothing leaves the vault until the person presses Allow once. */
function AssistantAsks({ notify }: { notify: (m: string) => void }) {
  const [asked, setAsked] = useState<AssistantRequest | null>(null);
  const [chosen, setChosen] = useState("");
  const [name, setName] = useState("");
  const [ready, setReady] = useState(false);
  const load = useCallback(() => api.assistantRequest().then((now) => { setAsked(now ?? null); return now; }).catch(() => { setAsked(null); return null; }), []);
  useEffect(() => {
    void load();
    const unlisten = listen("assistant-asks", () => { void load(); });
    return () => { unlisten.then((fn) => fn()); };
  }, [load]);
  const id = asked?.id;
  useEffect(() => {
    if (id === undefined) return;
    setChosen("");
    void load().then((now) => setName(now?.username ?? ""));
    // This window can jump in front in the middle of a double-click, so Allow starts a moment later.
    setReady(false);
    const soon = window.setTimeout(() => setReady(true), 1000);
    // Goes away by itself when the request is over.
    const timer = window.setInterval(load, 2000);
    return () => { window.clearInterval(timer); window.clearTimeout(soon); };
  }, [id, load]);
  if (!asked) return null;
  const only = asked.choices.length === 1 ? asked.choices[0].id : "";
  const card = asked.kind === "card";
  const signup = asked.kind === "signup";
  const item = signup ? name.trim() : chosen || only;
  async function answer(value: string | null) {
    try {
      await api.assistantAnswer(asked!.id, signup ? null : value, signup ? value : null);
      notify(value ? (card ? "Allowed. The card is being filled in Chrome." : signup ? "Allowed. The new login is saved." : "Allowed. Signing in in Chrome.") : "The assistant was told no");
    } catch (e) { notify(String(e)); }
    setAsked(null);
    // Step aside, so the page in Chrome is in front again.
    if (value) await getCurrentWindow().minimize().catch(() => undefined);
  }
  return (
    <Dialog
      title={card ? "An AI assistant wants to use a card" : signup ? "An AI assistant wants to make an account" : "An AI assistant wants to sign in"}
      size="small"
      onClose={() => answer(null)}
      actions={<>
        <button className="ghost" data-first onClick={() => answer(null)}>Don't allow</button>
        <button disabled={!item || !ready} onClick={() => answer(item)}>Allow once</button>
      </>}
    >
      <div className="asked">
        <strong>{asked.page}</strong>
        {asked.path.length > 1 && <span className="muted">{asked.path}</span>}
        {asked.host && <span>Card box by <strong>{asked.host}</strong></span>}
        {asked.note && <span className="muted">It says: {asked.note}</span>}
      </div>
      {signup ? (
        <label>Email or username<input value={name} maxLength={200} onChange={(e) => setName(e.target.value)} /></label>
      ) : (
        <div className="labelled">
          <span className="label-text">{card ? "Which card?" : "Which account?"}</span>
          <div className="pick-list asks" role="radiogroup" aria-label={card ? "Which card?" : "Which account?"}>
            {asked.choices.map((c) => (
              <button key={c.id} type="button" role="radio" aria-checked={item === c.id} className={`file-row ${item === c.id ? "active" : ""}`} onClick={() => setChosen(c.id)}>
                {c.title}<span className="muted">{card && c.detail ? `ending ${c.detail}` : c.detail}</span>
              </button>
            ))}
            {asked.choices.length === 0 && <div className="empty">You have no saved cards.</div>}
          </div>
        </div>
      )}
      <p className="muted">{card ? "This fills in the card. It doesn't press Pay. Check the shop and the total yourself. The card stays on the page, so an AI that controls your browser could read it." : signup ? "Ahiram makes a strong password and saves it. It stays in the form until that is sent, so an AI that controls your browser could read it." : "Ahiram doesn't tell the AI your password. It can use this account until you sign out."} If you didn't ask for this, don't allow it.</p>
    </Dialog>
  );
}

function NavBtn({ active, onClick, children, icon }: { active: boolean; onClick: () => void; children: ReactNode; icon?: ReactNode }) {
  return <button className={`nav-btn ${active ? "active" : ""}`} onClick={onClick}>{icon}{children}</button>;
}

const accountFields = (login: ItemSummary) => ({ linked: login.id, title: login.title, username: login.subtitle === login.url ? "" : login.subtitle, url: login.url });

function BackupCodes({ item, notify, onChanged }: { item: ItemDetailView; notify: (m: string) => void; onChanged: () => Promise<void> }) {
  const [text, setText] = useState<string | null>(null);
  const codes = readCodes(text ?? "");
  const show = () => api.revealSecret(item.id, "codes").then(setText).catch((e) => notify(String(e)));
  async function mark(at: number) {
    const next = writeCodes(codes.map((c, i) => i === at ? { ...c, used: !c.used } : c));
    try {
      await api.saveItemEdit(await api.getItemForEdit(item.id), { codes: next });
      setText(next);
      await onChanged();
    } catch (e) { notify(String(e)); }
  }
  return (
    <>
      <Field label="Account" value={item.username} onCopy={() => api.copySecret(item.id, "username").then(() => notify("Account copied"))} />
      <div className="field">
        <div className="field-label">Codes</div>
        <div className="codes">
          <div className="codes-head">
            <span>{text === null ? "Hidden" : `${codes.filter((c) => !c.used).length} of ${codes.length} left`}</span>
            <button className="ghost" onClick={text === null ? show : () => setText(null)}>{text === null ? "Show codes" : "Hide"}</button>
          </div>
          {codes.map((c, i) => (
            <div key={i} className={`code ${c.used ? "used" : ""}`}>
              <span className="mono">{c.code}</span>
              {!c.used && <button className="quiet" onClick={() => api.copyGenerated(c.code).then(() => notify("Code copied. Clipboard clears shortly if unchanged."))}>Copy</button>}
              <button className="quiet" onClick={() => mark(i)}>{c.used ? "Not used" : "Mark used"}</button>
            </div>
          ))}
        </div>
      </div>
    </>
  );
}

/** Says which saved account some backup codes are for. */
function AccountPicker({ logins, about, value, onChange }: { logins: ItemSummary[]; about: string; value: string; onChange: (login: ItemSummary | null) => void }) {
  const [query, setQuery] = useState("");
  const chosen = logins.find((i) => i.id === value);
  const q = query.trim().toLowerCase();
  const shown = useMemo(() => accountsFor(about, logins).sorted.filter((i) => `${i.title} ${i.subtitle} ${i.url}`.toLowerCase().includes(q)), [logins, about, q]);
  if (chosen) {
    return (
      <div className="labelled"><span className="label-text">Which account are these for?</span>
        <div className="field-value"><span>{chosen.title} · {chosen.subtitle}</span><button className="ghost" type="button" onClick={() => onChange(null)}>Change</button></div>
      </div>
    );
  }
  return (
    <div className="labelled">
      <label>Which account are these for?<input value={query} placeholder="Search your logins" onChange={(e) => setQuery(e.target.value)} /></label>
      <div className="pick-list short">
        {shown.map((login) => <button key={login.id} type="button" className="file-row" onClick={() => onChange(login)}>{login.title}<span className="muted">{login.subtitle}</span></button>)}
        {shown.length === 0 && <div className="empty">No matching logins. You can type the names below instead.</div>}
      </div>
    </div>
  );
}

const NEW_GROUP = "\n"; // can't be a real name

/** Makes a group, or changes its name and which logins are in it. */
function GroupModal({ name: before, start, logins, onClose, onDone }: { name: string; start?: string; logins: ItemSummary[]; onClose: () => void; onDone: (name: string, message: string) => void }) {
  const was = useMemo(() => new Set(logins.filter((i) => before ? groupOf(i) === before : i.id === start).map((i) => i.id)), [logins, before, start]);
  const [name, setName] = useState(before);
  const [chosen, setChosen] = useState(was);
  const [query, setQuery] = useState("");
  const [error, setError] = useState("");
  const own = !BUILT_IN.includes(before);
  const q = query.trim().toLowerCase();
  const shown = useMemo(() => logins
    .filter((i) => `${i.title} ${i.subtitle} ${i.url}`.toLowerCase().includes(q))
    .sort((a, b) => Number(was.has(b.id)) - Number(was.has(a.id)) || a.title.localeCompare(b.title)), [logins, q, was]);

  async function run(work: () => Promise<void>, name: string, message: string) {
    setError("");
    try { await work(); onDone(name, message); } catch (e) { setError(String(e)); }
  }
  function submit() {
    const typed = name.trim();
    if (!typed) { setError("Give the group a name."); return; }
    if (!chosen.size) { setError("Choose at least one login."); return; }
    // "shopping" means the Shopping group that is already there.
    const real = [...BUILT_IN, ...logins.map(groupOf)].find((g) => g !== before && g.toLowerCase() === typed.toLowerCase()) ?? typed;
    void run(async () => {
      await api.setGroup([...chosen], real);
      // Taken out: back to its automatic group, or Other when that is this very group.
      const out = logins.filter((i) => was.has(i.id) && !chosen.has(i.id));
      const stuck = out.filter((i) => automatic(i) === real);
      if (stuck.length) await api.setGroup(stuck.map((i) => i.id), OTHER);
      const rest = out.filter((i) => automatic(i) !== real);
      if (rest.length) await api.setGroup(rest.map((i) => i.id), "");
    }, real, before ? "Group saved" : `Group ${real} made`);
  }

  return (
    <Dialog
      title={before ? "Edit group" : "New group"}
      onClose={onClose}
      actions={<>
        {before && own && <button className="danger push" onClick={() => run(() => api.setGroup([...was], ""), "", "Group deleted. Its logins are still here.")}>Delete group</button>}
        <button className="ghost" onClick={onClose}>Cancel</button>
        <button onClick={submit}>{before ? "Save" : "Make group"}</button>
      </>}
    >
      <label>Name<input data-first maxLength={40} value={name} onChange={(e) => setName(e.target.value)} /></label>
      <label>Logins ({chosen.size} chosen)
        <input value={query} placeholder="Search titles, usernames, sites" onChange={(e) => setQuery(e.target.value)} />
      </label>
      <div className="pick-list">
        {shown.map((item) => (
          <Check key={item.id} label={item.subtitle ? `${item.title} · ${item.subtitle}` : item.title} checked={chosen.has(item.id)}
            onChange={(on) => setChosen((now) => { const next = new Set(now); if (on) next.add(item.id); else next.delete(item.id); return next; })} />
        ))}
        {shown.length === 0 && <div className="empty">No matching logins.</div>}
      </div>
      {error && <div className="error">{error}</div>}
    </Dialog>
  );
}

function ItemDetail({
  item, totpEnabled, group, related, onOpen, notify, onEdit, onDeleted, onChanged,
}: {
  item: ItemDetailView;
  totpEnabled: boolean;
  group: ReactNode;
  /** The backup codes of a login, or the login of some backup codes. */
  related: ItemSummary[];
  onOpen: (item: ItemSummary) => void;
  notify: (m: string) => void;
  onEdit: () => void;
  onDeleted: () => Promise<void>;
  onChanged: () => Promise<void>;
}) {
  const [revealed, setRevealed] = useState<Record<string, string>>({});
  const [totp, setTotp] = useState<TotpCode | null>(null);

  useEffect(() => {
    setRevealed({});
    if (!item.has_totp || !totpEnabled) {
      setTotp(null);
      return;
    }
    let alive = true;
    const tick = () => api.totp(item.id).then((code) => { if (alive) setTotp(code); }).catch(() => undefined);
    tick();
    const id = window.setInterval(tick, 1000);
    return () => {
      alive = false;
      window.clearInterval(id);
    };
  }, [item.id, item.has_totp, totpEnabled]);

  async function copy(field: string, label: string, secret: boolean) {
    await api.copySecret(item.id, field);
    notify(secret ? `${label} copied. Clipboard clears shortly if unchanged.` : `${label} copied`);
  }

  async function reveal(field: string) {
    if (revealed[field]) {
      setRevealed((current) => {
        const next = { ...current };
        delete next[field];
        return next;
      });
      return;
    }
    const value = await api.revealSecret(item.id, field);
    setRevealed((current) => ({ ...current, [field]: value }));
  }

  return (
    <div className="detail">
      <div className="detail-header">
        <div className="detail-identity">
          <div className="item-icon"><CategoryIcon category={item.category} size={22} /></div>
          <div>
            <div className="eyebrow">{CATEGORY_LABEL[item.category]}</div>
            <h2>{item.title}</h2>
          </div>
        </div>
        <div className="row">
          <button className="ghost" onClick={() => api.toggleFavorite(item.id).then(onChanged)}>
            {item.favorite ? "Unfavorite" : "Favorite"}
          </button>
          <button className="ghost" onClick={onEdit}>Edit</button>
          <button className="danger" onClick={async () => {
            if (!(await confirmDialog("Move this item to Trash? You can restore it for 30 days.", { okLabel: "Move to Trash", danger: true }))) return;
            await api.deleteItem(item.id);
            await onDeleted();
          }}>Delete</button>
        </div>
      </div>

      {item.category === "login" && (
        <>
          <Field label="Username" value={item.username} onCopy={() => copy("username", "Username", false)} />
          {item.has_password && (
            <SecretField
              label="Password"
              value={revealed.password}
              onToggle={() => reveal("password")}
              onCopy={() => copy("password", "Password", true)}
            />
          )}
          {item.has_previous_password && (
            <SecretField
              label="Previous password"
              value={revealed.previous_password}
              onToggle={() => reveal("previous_password")}
              onCopy={() => copy("previous_password", "Previous password", true)}
            />
          )}
          <Field label="Website" value={item.url} onCopy={() => copy("url", "Website", false)} />
          {item.has_totp && !totpEnabled && (
            <p className="honesty">This item has a stored 2FA seed. Turn on two-factor codes in Settings to show the current code.</p>
          )}
          {totp && (
            <div className="field">
              <div className="field-label">One-time code</div>
              <div className="field-value totp-row">
                <div className="totp-code">{totp.code}</div>
                <div className="totp-timer">{totp.remaining}s</div>
                <button className="ghost" onClick={() => copy("totp_code", "Code", true)}>Copy</button>
              </div>
              <p className="honesty">The TOTP seed lives in this same vault. It helps against a stolen website password, not against someone who already unlocked Ahiram.</p>
            </div>
          )}
        </>
      )}

      {item.category === "card" && (
        <>
          <Field label="Cardholder" value={item.cardholder} onCopy={() => copy("cardholder", "Cardholder", false)} />
          {item.has_card_number && <SecretField label="Card number" value={revealed.card_number} onToggle={() => reveal("card_number")} onCopy={() => copy("card_number", "Card number", true)} />}
          <Field label="Expiry" value={item.card_expiry} onCopy={() => copy("card_expiry", "Expiry", false)} />
          {item.has_card_cvv && <SecretField label="CVV" value={revealed.card_cvv} onToggle={() => reveal("card_cvv")} onCopy={() => copy("card_cvv", "CVV", true)} />}
          {item.has_card_pin && <SecretField label="PIN" value={revealed.card_pin} onToggle={() => reveal("card_pin")} onCopy={() => copy("card_pin", "PIN", true)} />}
        </>
      )}

      {item.category === "api_key" && (
        <>
          {item.has_api_key && <SecretField label="API key" value={revealed.api_key} onToggle={() => reveal("api_key")} onCopy={() => copy("api_key", "API key", true)} />}
          {item.has_api_secret && <SecretField label="API secret" value={revealed.api_secret} onToggle={() => reveal("api_secret")} onCopy={() => copy("api_secret", "API secret", true)} />}
          {item.has_license_key && <SecretField label="License key" value={revealed.license_key} onToggle={() => reveal("license_key")} onCopy={() => copy("license_key", "License key", true)} />}
          <Field label="Username" value={item.username} onCopy={() => copy("username", "Username", false)} />
        </>
      )}

      {item.category === "codes" && <BackupCodes key={item.id} item={item} notify={notify} onChanged={onChanged} />}
      {related.map((other) => (
        <div key={other.id} className="field">
          <div className="field-label">{item.category === "codes" ? "Belongs to" : "Backup codes"}</div>
          <div className="field-value"><span>{item.category === "codes" ? `${other.title} · ${other.subtitle}` : other.subtitle}</span><button className="ghost" onClick={() => onOpen(other)}>Open</button></div>
        </div>
      ))}
      {group}
      {item.has_notes && (
        <SecretField
          label="Notes"
          value={revealed.notes}
          onToggle={() => reveal("notes")}
          onCopy={() => copy("notes", "Notes", true)}
        />
      )}
      {item.tags.length > 0 && <div className="tags">{item.tags.map((tag) => <span key={tag}>{tag}</span>)}</div>}
    </div>
  );
}

function Field({ label, value, onCopy }: { label: string; value: string; onCopy: () => void }) {
  if (!value) return null;
  return (
    <div className="field">
      <div className="field-label">{label}</div>
      <div className="field-value">
        <span>{value}</span>
        <button className="ghost" onClick={onCopy}>Copy</button>
      </div>
    </div>
  );
}

function SecretField({
  label, value, onToggle, onCopy,
}: { label: string; value?: string; onToggle: () => void; onCopy: () => void }) {
  return (
    <div className="field">
      <div className="field-label">{label}</div>
      <div className="field-value">
        <span className="mono">{value ?? "••••••••••••"}</span>
        <button className="ghost" onClick={onToggle}>{value ? "Hide" : "Reveal"}</button>
        <button className="ghost" onClick={onCopy}>Copy</button>
      </div>
    </div>
  );
}

function emptyEdit(category: Category): ItemEditView {
  return {
    id: "",
    category,
    favorite: false,
    created_at: 0,
    updated_at: 0,
    title: "",
    username: "",
    url: "",
    tags: [],
    cardholder: "",
    card_expiry: "",
    has_password: false,
    has_notes: false,
    has_totp: false,
    has_card_number: false,
    has_card_cvv: false,
    has_card_pin: false,
    has_api_key: false,
    has_api_secret: false,
    has_license_key: false,
    has_codes: false,
    linked: "",
  };
}

function SecretEditField({
  label, itemId, field, present, value, removed, multiline, extra, onChange, onRemove, onKeep,
}: {
  label: string;
  itemId: string;
  field: string;
  present: boolean;
  value: string | null;
  removed: boolean;
  multiline?: boolean;
  extra?: ReactNode;
  onChange: (value: string | null) => void;
  onRemove: () => void;
  onKeep: () => void;
}) {
  const [revealed, setRevealed] = useState("");
  const [editingNotes, setEditingNotes] = useState(false);
  const showUnchanged = present && Boolean(itemId) && value === null && !removed && !editingNotes;
  return (
    <div className="secret-edit">
      <div className="field-label">{label}</div>
      {removed ? (
        <div className="row">
          <span>removed</span>
          <button className="ghost" type="button" onClick={onKeep}>Keep the old one</button>
        </div>
      ) : showUnchanged ? (
        <div className="row">
          <span>unchanged</span>
          <button className="ghost" type="button" onClick={() => onChange("")}>Replace</button>
          <button className="ghost" type="button" onClick={onRemove}>Remove</button>
          <button
            className="ghost"
            type="button"
            onClick={async () => {
              const next = await api.revealSecret(itemId, field);
              setRevealed(next);
              if (multiline) {
                setEditingNotes(true);
                onChange(next);
              }
            }}
          >
            Reveal
          </button>
          {revealed && !multiline && <span className="mono revealed-secret">{revealed}</span>}
        </div>
      ) : (
        <div className="row fill">
          {multiline ? (
            <textarea aria-label={label} value={value ?? ""} onChange={(e) => onChange(e.target.value)} />
          ) : (
            <input aria-label={label} value={value ?? ""} onChange={(e) => onChange(e.target.value)} />
          )}
          {extra}
          {present && itemId && (
            <button className="ghost" type="button" onClick={onKeep}>Keep the old one</button>
          )}
        </div>
      )}
    </div>
  );
}

function ItemEditor({ item, logins, about, codes, onDirty, onCancel, onSaved }: { item: ItemEditView; logins: ItemSummary[]; about: string; codes?: string; onDirty: () => void; onCancel: () => void; onSaved: (item: ItemDetailView) => void }) {
  const [draft, setDraft] = useState<ItemEditView>(item);
  // Kept as typed, so a comma can be entered. Split into tags only when saving.
  const [tagText, setTagText] = useState(item.tags.join(", "));
  const [secrets, setSecrets] = useState<ItemSecretPatch>(codes ? { codes } : {});
  const [removed, setRemoved] = useState<Record<string, boolean>>({});
  const [error, setError] = useState("");
  const set = (patch: Partial<ItemEditView>) => { onDirty(); setDraft((d) => ({ ...d, ...patch })); };
  const setSecret = (key: keyof ItemSecretPatch, value: string | null) => {
    onDirty();
    setRemoved((current) => ({ ...current, [key]: false }));
    setSecrets((s) => ({ ...s, [key]: value }));
  };
  const keepSecret = (key: keyof ItemSecretPatch) => {
    setRemoved((current) => ({ ...current, [key]: false }));
    setSecrets((s) => {
      const next = { ...s };
      delete next[key];
      return next;
    });
  };
  const removeSecret = (key: keyof ItemSecretPatch) => {
    onDirty();
    setRemoved((current) => ({ ...current, [key]: true }));
    setSecrets((s) => ({ ...s, [key]: "" }));
  };

  async function saveDraft() {
    try {
      const patch: ItemSecretPatch = {};
      for (const [key, value] of Object.entries(secrets) as [keyof ItemSecretPatch, string | null | undefined][]) {
        if (removed[key]) {
          patch[key] = "";
        } else if (typeof value === "string" && value !== "") {
          patch[key] = value;
        }
      }
      const saved = await api.saveItemEdit({
        ...draft,
        tags: tagText.split(",").map((t) => t.trim()).filter(Boolean),
      }, patch);
      onSaved(saved);
    } catch (e) {
      setError(String(e));
    }
  }

  async function fillGenerated() {
    const password = await api.generate({
      length: 20, uppercase: true, lowercase: true, numbers: true, symbols: true,
      passphrase: false, word_count: 5, separator: "-",
    });
    setSecret("password", password);
  }

  return (
    <div className="detail editor">
      <h2>{draft.id ? "Edit item" : `New ${ONE_OF[draft.category]}`}</h2>
      {draft.category === "codes" && (
        <AccountPicker logins={logins} about={about} value={draft.linked ?? ""} onChange={(login) => set(login ? accountFields(login) : { linked: "" })} />
      )}
      {draft.id && draft.category !== "codes" && <Select<Category> label="Category" value={draft.category} onChange={(category) => set({ category })} options={[["login", "Login"], ["card", "Payment Card"], ["api_key", "API Key / License"], ["note", "Secure Note"]]} />}
      <label>Title<input value={draft.title} onChange={(e) => set({ title: e.target.value })} /></label>
      {draft.category === "login" && (
        <>
          <label>Username<input value={draft.username} onChange={(e) => set({ username: e.target.value })} /></label>
          <SecretEditField label="Password" itemId={draft.id} field="password" present={draft.has_password} value={secrets.password ?? null} removed={Boolean(removed.password)} onChange={(v) => setSecret("password", v)} onRemove={() => removeSecret("password")} onKeep={() => keepSecret("password")} extra={<button className="ghost" type="button" onClick={fillGenerated}>Generate</button>} />
          <label>Website<input value={draft.url} onChange={(e) => set({ url: e.target.value })} /></label>
          <SecretEditField label="TOTP secret or otpauth URI" itemId={draft.id} field="totp" present={draft.has_totp} value={secrets.totp ?? null} removed={Boolean(removed.totp)} onChange={(v) => setSecret("totp", v)} onRemove={() => removeSecret("totp")} onKeep={() => keepSecret("totp")} />
          <p className="honesty">A TOTP seed stored here is convenient, and it is only as safe as this vault.</p>
        </>
      )}
      {draft.category === "card" && (
        <>
          <label>Cardholder<input value={draft.cardholder} onChange={(e) => set({ cardholder: e.target.value })} /></label>
          <SecretEditField label="Card number" itemId={draft.id} field="card_number" present={draft.has_card_number} value={secrets.card_number ?? null} removed={Boolean(removed.card_number)} onChange={(v) => setSecret("card_number", v)} onRemove={() => removeSecret("card_number")} onKeep={() => keepSecret("card_number")} />
          <label>Expiry<input value={draft.card_expiry} onChange={(e) => set({ card_expiry: e.target.value })} /></label>
          <SecretEditField label="CVV" itemId={draft.id} field="card_cvv" present={draft.has_card_cvv} value={secrets.card_cvv ?? null} removed={Boolean(removed.card_cvv)} onChange={(v) => setSecret("card_cvv", v)} onRemove={() => removeSecret("card_cvv")} onKeep={() => keepSecret("card_cvv")} />
          <SecretEditField label="PIN" itemId={draft.id} field="card_pin" present={draft.has_card_pin} value={secrets.card_pin ?? null} removed={Boolean(removed.card_pin)} onChange={(v) => setSecret("card_pin", v)} onRemove={() => removeSecret("card_pin")} onKeep={() => keepSecret("card_pin")} />
        </>
      )}
      {draft.category === "codes" && (
        <>
          <label>Account<input value={draft.username} placeholder="Username or email" onChange={(e) => set({ username: e.target.value })} /></label>
          <SecretEditField label="Backup codes, one on each line" itemId={draft.id} field="codes" present={Boolean(draft.has_codes)} value={secrets.codes ?? null} removed={Boolean(removed.codes)} multiline onChange={(v) => setSecret("codes", v)} onRemove={() => removeSecret("codes")} onKeep={() => keepSecret("codes")} />
        </>
      )}
      {draft.category === "api_key" && (
        <>
          <SecretEditField label="API key" itemId={draft.id} field="api_key" present={draft.has_api_key} value={secrets.api_key ?? null} removed={Boolean(removed.api_key)} onChange={(v) => setSecret("api_key", v)} onRemove={() => removeSecret("api_key")} onKeep={() => keepSecret("api_key")} />
          <SecretEditField label="API secret" itemId={draft.id} field="api_secret" present={draft.has_api_secret} value={secrets.api_secret ?? null} removed={Boolean(removed.api_secret)} onChange={(v) => setSecret("api_secret", v)} onRemove={() => removeSecret("api_secret")} onKeep={() => keepSecret("api_secret")} />
          <SecretEditField label="License key" itemId={draft.id} field="license_key" present={draft.has_license_key} value={secrets.license_key ?? null} removed={Boolean(removed.license_key)} onChange={(v) => setSecret("license_key", v)} onRemove={() => removeSecret("license_key")} onKeep={() => keepSecret("license_key")} />
          <label>Username<input value={draft.username} onChange={(e) => set({ username: e.target.value })} /></label>
        </>
      )}
      <SecretEditField label="Notes" itemId={draft.id} field="notes" present={draft.has_notes} value={secrets.notes ?? null} removed={Boolean(removed.notes)} multiline onChange={(v) => setSecret("notes", v)} onRemove={() => removeSecret("notes")} onKeep={() => keepSecret("notes")} />
      <label>Tags (comma separated)
        <input value={tagText} onChange={(e) => { onDirty(); setTagText(e.target.value); }} />
      </label>
      <Check label="Favorite" checked={draft.favorite} onChange={(favorite) => set({ favorite })} />
      {error && <div className="error">{error}</div>}
      <div className="row editor-actions">
        <button onClick={saveDraft}>Save</button>
        <button className="ghost" onClick={onCancel}>Cancel</button>
      </div>
    </div>
  );
}

function TrashPane({ notify, onRestored }: { notify: (m: string) => void; onRestored: () => Promise<void> }) {
  const [items, setItems] = useState<ItemSummary[]>([]);
  useEffect(() => {
    api.listTrash().then(setItems).catch((e) => notify(String(e)));
  }, [notify]);
  return (
    <section className="full-pane">
      <h2>Trash</h2>
      <p className="muted">Deleted items stay here for 30 days, then they are removed.</p>
      {items.length === 0 && <p className="muted">Trash is empty.</p>}
      {items.map((item) => (
        <div key={item.id} className="health-row">
          <span>{item.title}</span>
          <button className="ghost" onClick={() => api.restoreItem(item.id).then(() => api.listTrash()).then(setItems).then(() => onRestored()).then(() => notify("Item restored"))}>Restore</button>
        </div>
      ))}
    </section>
  );
}

function WatchtowerPane({ onOpen }: { onOpen: (id: string) => void }) {
  const [report, setReport] = useState<WatchtowerReport | null>(null);
  const [total, setTotal] = useState(0);
  useEffect(() => {
    api.watchtower().then(setReport).catch(() => undefined);
    api.listItems({ category: "login" }).then((items) => setTotal(items.length)).catch(() => undefined);
  }, []);
  const score = useMemo(() => {
    if (!report) return 100;
    const bad = new Set([...report.weak, ...report.short, ...report.reused.flatMap((group) => group.items)].map((item) => item.id));
    return total ? Math.max(0, Math.round((100 * (total - bad.size)) / total)) : 100;
  }, [report, total]);
  if (!report) return <section className="full-pane">Checking password health…</section>;
  const scoreColor = score >= 80 ? "var(--ok)" : score >= 55 ? "var(--warn)" : "var(--danger)";
  return (
    <section className="full-pane">
      <div className="watchtower-hero">
        <div className="score-ring" style={{ ["--score" as string]: score, ["--score-color" as string]: scoreColor }}>
          <div>
            <strong>{score}%</strong>
            <span>healthy</span>
          </div>
        </div>
        <div>
          <h2>Password health</h2>
          <p className="muted">{total} logins checked for passwords that are easy to guess, shorter than 12 characters, or used more than once. The number is the share with none of those. Ahiram stays offline, so it can't tell you about leaked passwords.</p>
        </div>
      </div>
      <div className="metric-grid">
        <MetricCard label="Weak" value={report.weak.length} tone={report.weak.length ? "bad" : "ok"} />
        <MetricCard label="Short" value={report.short.length} tone={report.short.length ? "warn" : "ok"} />
        <MetricCard label="Reused groups" value={report.reused.length} tone={report.reused.length ? "bad" : "ok"} />
        <MetricCard label="No 2FA code saved" value={report.missing_totp.length} tone={report.missing_totp.length ? "warn" : "ok"} />
      </div>
      <HealthGroup title="Weak passwords" items={report.weak} onOpen={onOpen} />
      <HealthGroup title="Short passwords" items={report.short} onOpen={onOpen} />
      <h3>Reused passwords</h3>
      {report.reused.length === 0 && <p className="muted">No reused passwords.</p>}
      {report.reused.map((group, idx) => (
        <div key={idx} className="health-card">
          <strong>{group.count} items share a password</strong>
          {group.items.map((item) => (
            <button key={item.id} className="linkish" onClick={() => onOpen(item.id)}>{item.title}</button>
          ))}
        </div>
      ))}
      <HealthGroup title="No 2FA code saved in Ahiram" items={report.missing_totp} onOpen={onOpen} />
    </section>
  );
}

function MetricCard({ label, value, tone }: { label: string; value: number; tone: "ok" | "warn" | "bad" }) {
  return (
    <div className={`metric-card ${tone}`}>
      <div className="muted">{label}</div>
      <strong>{value}</strong>
    </div>
  );
}

function HealthGroup({ title, items, onOpen }: { title: string; items: ItemSummary[]; onOpen: (id: string) => void }) {
  return (
    <>
      <h3>{title}</h3>
      {items.length === 0 && <p className="muted">None found.</p>}
      {items.map((item) => (
        <button key={item.id} className="health-row" onClick={() => onOpen(item.id)}>
          <span>{item.title}</span>
          <span className="muted">{item.subtitle}</span>
        </button>
      ))}
    </>
  );
}

function SettingsPane({
  status, notify, onRestore,
}: { status: VaultStatus; notify: (m: string) => void; onRestore: () => void }) {
  const [settings, setSettings] = useState<AppSettings | null>(null);
  const [backups, setBackups] = useState<BackupInfo[]>([]);
  const [health, setHealth] = useState<BackupHealth | null>(null);
  const [totpWarning, setTotpWarning] = useState(false);
  const [actionError, setActionError] = useState("");
  const [passwordChanges, setPasswordChanges] = useState(0);

  const reload = useCallback(async () => {
    const fresh = await api.getSettings();
    // Keep what is being edited on this page. Only the backup records change by themselves.
    setSettings((now) => now ? { ...now, last_secondary_backup_at: fresh.last_secondary_backup_at, last_secondary_reminder_at: fresh.last_secondary_reminder_at, pending_backup_verify: fresh.pending_backup_verify } : fresh);
    setBackups(await api.listBackups());
    setHealth(await api.backupHealth());
  }, []);

  useEffect(() => { reload().catch((e) => notify(String(e))); }, [reload, notify]);

  /** Asks for the folder the first time, remembers it, and makes the backup in one go. */
  async function updateSecondary() {
    setActionError("");
    try {
      let folder = settings?.backup_secondary_dir.trim() ?? "";
      if (!folder) folder = (await open({ directory: true, title: "Choose a folder for the second backup" })) ?? "";
      if (!folder) return;
      const saved = await api.getSettings();
      if (saved.backup_secondary_dir !== folder) await api.updateSettings({ ...saved, backup_secondary_dir: folder });
      setSettings((now) => now && { ...now, backup_secondary_dir: folder });
      await api.createSecondaryBackup();
      await reload();
      notify("Secondary backup created");
    } catch (e) {
      setActionError(String(e));
    }
  }

  if (!settings) return <section className="full-pane">Loading settings…</section>;

  return (
    <section className="full-pane">
      <h2>Settings and backups</h2>
      {actionError && <div className="error">{actionError}</div>}
      {health?.warnings.map((warning) => <div key={warning} className="notice">{warning}</div>)}

      <div className="card">
      <h3>General</h3>
      <div className="pair">
        <NumberField label="Auto-lock after minutes" min={1} value={settings.auto_lock_minutes} onChange={(auto_lock_minutes) => setSettings({ ...settings, auto_lock_minutes })} />
        <NumberField label="Clear the clipboard after seconds" min={5} value={settings.clipboard_clear_seconds} onChange={(clipboard_clear_seconds) => setSettings({ ...settings, clipboard_clear_seconds })} />
      </div>
      <label>Quick-search shortcut
        <input value={settings.quick_search_shortcut}
          onChange={(e) => setSettings({ ...settings, quick_search_shortcut: e.target.value })} />
      </label>
      <Check label="Enable two-factor (TOTP) codes" checked={settings.totp_enabled} onChange={(totp_enabled) => { setSettings({ ...settings, totp_enabled }); setTotpWarning(totp_enabled); }} />
      {totpWarning && (
        <div className="notice">
          Do not store 2FA codes for your email or bank in the same vault as those passwords. If this vault is unlocked, both secrets are available together.
        </div>
      )}
      <FolderField label="Backup folder" value={settings.backup_primary_dir} placeholder="Inside the vault folder" onChange={(backup_primary_dir) => setSettings({ ...settings, backup_primary_dir })} />
      <FolderField label="Second backup folder" value={settings.backup_secondary_dir} placeholder="For example, on a USB drive" onChange={(backup_secondary_dir) => setSettings({ ...settings, backup_secondary_dir })} />
      <NumberField label="Backups to keep" min={14} value={settings.backup_keep} onChange={(backup_keep) => setSettings({ ...settings, backup_keep })} />
      <p className="muted">The shortcut opens Quick Search from anywhere. Inside Ahiram, Ctrl+K does the same.</p>
      <div className="row">
        <button onClick={() => { setActionError(""); api.updateSettings(settings).then(() => notify("Settings saved")).catch((e) => setActionError(String(e))); }}>Save settings</button>
      </div>
      </div>

      <div className="card">
      <h3>Encrypted backups</h3>
      <p className="muted">Keep a backup off this disk if you can, for example a USB drive. Restore on a new PC needs the Secret Key and Master Password.</p>
      <div className="row">
        <button onClick={() => {
          setActionError("");
          api.createBackup().then(() => reload()).then(() => notify("Primary backup created and verified")).catch((e) => setActionError(String(e)));
        }}>Create primary backup</button>
        <button className="ghost" onClick={updateSecondary}>Update secondary backup</button>
        <button className="ghost" onClick={async () => {
          if (!isTauri()) return;
          const path = await save({ defaultPath: "ahiram-export.sbx", filters: [{ name: "Ahiram encrypted export", extensions: ["sbx"] }] });
          if (path) {
            const result = await api.exportEncrypted(path);
            notify(result.warning);
          }
        }}>Export encrypted archive</button>
        <button className="ghost" onClick={async () => {
          if (!(await confirmDialog("Export a PLAIN CSV? This file is unencrypted and contains every password.", { okLabel: "Export", danger: true }))) return;
          if (!isTauri()) return;
          const path = await save({ defaultPath: "ahiram-export.csv", filters: [{ name: "CSV", extensions: ["csv"] }] });
          if (path) {
            try {
              setActionError("");
              let result = await api.exportPlaintextCsv(path);
              if (result.needs_skip_confirmation) {
                const names = (result.damaged_items || []).map((item) => `${item.title} (${item.id})`).join(", ");
                const skip = await confirmDialog(`These items could not be read: ${names}. Skip them and export the rest of the vault?`);
                if (!skip) {
                  setActionError(result.warning);
                  return;
                }
                result = await api.exportPlaintextCsv(path, true);
              }
              if (result.warning) await request({ kind: "ask", message: result.warning, okOnly: true });
              if (result.skipped_items && result.skipped_items.length > 0) {
                setActionError(`Skipped damaged items: ${result.skipped_items.map((item) => `${item.title} (${item.id})`).join(", ")}`);
              }
            } catch (e) {
              setActionError(String(e));
            }
          }
        }}>Export plain CSV</button>
        <button className="ghost" onClick={async () => {
          if (!isTauri()) return;
          const folder = await open({ directory: true, multiple: false, title: "Choose a folder for the backup" });
          if (typeof folder === "string") {
            try {
              setActionError("");
              await api.createBackup(folder);
              notify("Backup saved in the chosen folder");
            } catch (e) {
              setActionError(String(e));
            }
          }
        }}>Save backup as…</button>
        <button className="ghost" onClick={async () => {
          const confirmed = await confirmDialog("Restore will replace the current vault. Ahiram keeps a dated safety copy of the vault being replaced. Continue?");
          if (!confirmed) return;
          onRestore();
        }}>Restore backup…</button>
      </div>
      {backups.length > 0 && (
        <div className="rows">
          {backups.map((b) => (
            <div key={b.path} className="health-row">
              <span className="mono">{b.file_name}</span>
              <span className="muted">{Math.round(b.size_bytes / 1024)} KB</span>
            </div>
          ))}
        </div>
      )}
      </div>

      <HelloSettings key={`hello-${passwordChanges}`} notify={notify} />
      <StickSettings key={`stick-${passwordChanges}`} notify={notify} />
      {isTauri() && <ChromeSettings notify={notify} />}
      <EmergencyKitSettings notify={notify} />
      <PasswordChangeForm notify={notify} onChanged={() => setPasswordChanges((n) => n + 1)} />

      <div className="card">
        <h3>About this vault</h3>
        <p className="muted">Your vault is on this PC only. It needs your Master Password and the Secret Key kept for your user account. It can't protect you from harmful programs running while it's unlocked.</p>
        <p className="muted path">{status.data_dir}</p>
        <div className="row"><button className="ghost" onClick={() => api.quit()}>Quit Ahiram</button></div>
      </div>
    </section>
  );
}

function FolderField({ label, value, placeholder, onChange }: { label: string; value: string; placeholder: string; onChange: (value: string) => void }) {
  return (
    <div className="row fill bottom">
      <label>{label}<input value={value} placeholder={placeholder} onChange={(e) => onChange(e.target.value)} /></label>
      <button className="ghost" type="button" aria-label={`Choose ${label.toLowerCase()}`} onClick={async () => { const folder = await open({ directory: true, title: label }); if (folder) onChange(folder); }}>Choose…</button>
    </div>
  );
}

/** The steps that the two cards for quick logins share. */
function useLoginCard<T>(load: () => Promise<T>, notify: (m: string) => void) {
  const [now, setNow] = useState<T | null>(null);
  const [password, setPassword] = useState("");
  const [show, setShow] = useState(false);
  const [busy, setBusy] = useState(false);
  const [error, setError] = useState("");
  const reload = useCallback(() => load().then(setNow), [load]);
  useEffect(() => { reload().catch((e) => setError(String(e))); }, [reload]);

  async function run(step: () => Promise<void>, done: string) {
    setBusy(true);
    setError("");
    try {
      await step();
      setPassword("");
      setShow(false);
      await reload();
      notify(done);
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }
  return { now, password, setPassword, show, setShow, busy, error, run };
}

function HelloSettings({ notify }: { notify: (m: string) => void }) {
  const { now: hello, password, setPassword, show, setShow, busy, error, run } = useLoginCard<HelloStatus>(api.helloStatus, notify);

  return (
    <div className="card">
      <h3>Face, fingerprint or PIN</h3>
      {hello?.enabled ? (
        <>
          <p className="muted">Windows Hello is on for this vault. Your Master Password always works too, and Ahiram asks for it every two weeks.</p>
          <div className="row"><button className="ghost" disabled={busy} onClick={() => run(api.helloTurnOff, "Windows Hello is off for this vault")}>Turn off Windows Hello</button></div>
        </>
      ) : hello?.available ? (
        <>
          <p className="muted">Open Ahiram with Windows Hello. Windows checks your face or fingerprint on this PC and never shows it to Ahiram. The key stays in this PC's security chip.</p>
          <div className="notice">Windows always accepts your Windows PIN too. Anyone who knows it, or whose face or fingerprint is saved in your Windows account, could then open this vault.</div>
          <PasswordField label="Master Password to turn on Windows Hello" value={password} onChange={setPassword} show={show} onShow={setShow} />
          <div className="row"><button disabled={busy || !password} onClick={() => run(() => api.helloTurnOn(password), "Windows Hello is on for this vault")}>{busy ? "Waiting for Windows…" : "Turn on Windows Hello"}</button></div>
          <p className="muted">Windows asks twice: once to make the key and once to try it.</p>
        </>
      ) : (
        <p className="muted">{hello ? hello.message : "Checking this PC…"}</p>
      )}
      {error && <div className="error">{error}</div>}
    </div>
  );
}

function StickSettings({ notify }: { notify: (m: string) => void }) {
  const { now: stick, password, setPassword, show, setShow, busy, error, run } = useLoginCard<StickStatus>(api.stickStatus, notify);
  const [sticks, setSticks] = useState<StickChoice[]>([]);
  const [chosen, setChosen] = useState("");
  const canTurnOn = !!stick?.available && !stick.enabled;

  useEffect(() => {
    if (!canTurnOn || busy) return;
    const look = () => api.stickList().then(setSticks).catch(() => setSticks([]));
    void look();
    const timer = setInterval(look, 2000);
    return () => clearInterval(timer);
  }, [canTurnOn, busy]);

  const picked = sticks.some((s) => s.root === chosen);

  return (
    <div className="card">
      <h3>USB stick</h3>
      {stick?.enabled ? (
        <>
          <p className="muted">Your USB stick opens this vault. Ahiram locks when you pull it out. Your Master Password always works too, and Ahiram asks for it every two weeks.</p>
          <p className="muted">Lost the stick? Turn this off. It then opens nothing.</p>
          {stick.behind && <div className="notice">The stick didn't get its new code, so its last code still works. Leave it in until the vault is open. If you see this often, the stick may be wearing out.</div>}
          <div className="row"><button className="ghost" disabled={busy} onClick={() => run(api.stickTurnOff, "The USB stick is off for this vault")}>Turn off USB stick</button></div>
        </>
      ) : stick?.available ? (
        <>
          <p className="muted">Plug the stick in and Ahiram opens. Pull it out and Ahiram locks. Any normal USB stick works, the files on it stay as they are, and it opens the vault on this PC only.</p>
          <div className="notice">There is no PIN. Anyone who has the stick and can use this PC while you're signed in to Windows can open the vault. So can a harmful program on this PC while the stick is in. Keep the stick with you, and don't leave it plugged in.</div>
          <div className="pick-list asks" role="radiogroup" aria-label="USB stick">
            {sticks.map((s) => (
              <button key={s.root} type="button" role="radio" aria-checked={chosen === s.root} className={`file-row ${chosen === s.root ? "active" : ""}`} onClick={() => setChosen(s.root)}>{s.label}</button>
            ))}
          </div>
          {!sticks.length && <p className="muted">Plug in a USB stick to see it here.</p>}
          <PasswordField label="Master Password to turn on the stick" value={password} onChange={setPassword} show={show} onShow={setShow} />
          <div className="row"><button disabled={busy || !password || !picked} onClick={() => run(() => api.stickTurnOn(password, chosen), "Your USB stick now opens this vault")}>{busy ? "Setting up the stick…" : "Turn on USB stick"}</button></div>
        </>
      ) : (
        <p className="muted">{stick ? stick.message : "Checking this PC…"}</p>
      )}
      {error && <div className="error">{error}</div>}
    </div>
  );
}

function ChromeSettings({ notify }: { notify: (m: string) => void }) {
  const [status, setStatus] = useState<{ connected: boolean; waiting: boolean; folder: string } | null>(null);
  const [code, setCode] = useState("");
  const [error, setError] = useState("");
  const load = useCallback(() => api.chromeStatus().then((now) => { setStatus(now); if (!now.waiting) setCode(""); }).catch((e) => setError(String(e))), []);
  useEffect(() => { void load(); }, [load]);
  // While a code is showing, watch for Chrome to use it.
  useEffect(() => {
    if (!code) return;
    const id = window.setInterval(load, 1500);
    return () => window.clearInterval(id);
  }, [code, load]);
  async function connect() {
    setError("");
    try { setCode(await api.connectChrome()); } catch (e) { setError(String(e)); }
  }

  return (
    <div className="card">
      <h3>Chrome</h3>
      {status?.connected && !code ? (
        <>
          <p className="muted">Chrome is connected. While Ahiram is unlocked, click a sign-in box on a website to use your saved login, or a new-password box to make a strong one. A password only goes to the site it was saved for. Payment cards show on card boxes. Secure notes, API keys and backup codes are never shared with Chrome.</p>
          <div className="row"><button className="ghost" onClick={connect}>Connect again</button><button className="ghost" onClick={async () => {
            setError("");
            try { await api.disconnectChrome(); await load(); notify("Chrome disconnected"); } catch (e) { setError(String(e)); }
          }}>Disconnect Chrome</button></div>
        </>
      ) : (
        <>
          <p className="muted">Use your logins and payment cards on websites. Chrome talks to Ahiram on this PC only, and only while it's unlocked.</p>
          <ol className="steps">
            <li>In Chrome, open <strong>chrome://extensions</strong> and turn on <strong>Developer mode</strong>.</li>
            <li>Press <strong>Load unpacked</strong> and choose this folder:
              <div className="row fill"><span className="muted path">{status?.folder}</span><button className="ghost" onClick={() => navigator.clipboard.writeText(status?.folder ?? "").then(() => notify("Folder copied")).catch((e) => setError(String(e)))}>Copy</button></div>
            </li>
            <li>Press <strong>Connect Chrome</strong> below. In Chrome, click the Ahiram button in the toolbar and type the code.</li>
          </ol>
          {code && <div className="secret-key" aria-live="polite">{code}</div>}
          <div className="row"><button onClick={connect}>{code ? "Get a new code" : "Connect Chrome"}</button></div>
        </>
      )}
      {error && <div className="error">{error}</div>}
    </div>
  );
}

function EmergencyKitSettings({ notify }: { notify: (m: string) => void }) {
  const [show, setShow] = useState(false);
  const [masterPassword, setMasterPassword] = useState("");
  const [kit, setKit] = useState<import("./types").EmergencyKitView | null>(null);
  const [savedPath, setSavedPath] = useState("");
  const [warning, setWarning] = useState("");
  const [error, setError] = useState("");

  async function viewKit() {
    setError("");
    try {
      const viewed = await api.viewEmergencyKit(masterPassword);
      setKit(viewed);
      setSavedPath(viewed.saved_path || "");
    } catch (e) {
      setKit(null);
      setError(String(e));
    }
  }

  async function saveKit() {
    setError("");
    setWarning("");
    try {
      if (!masterPassword) {
        setError("Re-enter your Master Password to save the Emergency Kit.");
        return;
      }
      await api.viewEmergencyKit(masterPassword);
      if (!isTauri()) return;
      const path = await save({
        defaultPath: "Ahiram-Emergency-Kit.pdf",
        filters: [{ name: "PDF", extensions: ["pdf"] }],
      });
      if (!path) return;
      const cloudWarning = await api.emergencyKitCloudWarning(path);
      if (cloudWarning) {
        setWarning(cloudWarning);
        if (!(await confirmDialog(cloudWarning))) return;
      }
      const saved = await api.saveEmergencyKit(path, undefined, masterPassword);
      setMasterPassword("");
      setSavedPath(saved.path);
      if (saved.warning) setWarning(saved.warning);
      notify("Emergency Kit PDF saved");
    } catch (e) {
      setError(String(e));
    }
  }

  async function openKit() {
    setError("");
    try {
      if (!masterPassword) {
        setError("Re-enter your Master Password to print the Emergency Kit.");
        return;
      }
      await api.viewEmergencyKit(masterPassword);
      await api.openEmergencyKit(masterPassword);
      setMasterPassword("");
      notify("Opened Emergency Kit");
    } catch (e) {
      setError(String(e));
    }
  }

  async function deleteKit() {
    setError("");
    try {
      await api.deleteEmergencyKit();
      setSavedPath("");
      notify("Saved Emergency Kit file deleted");
    } catch (e) {
      setError(String(e));
    }
  }

  return (
    <div className="card">
      <h3>Emergency Kit</h3>
      <p className="muted">Re-enter your Master Password to view, save, or print the Emergency Kit again. Ahiram saves one PDF to a folder you choose.</p>
      <p className="muted">Do not save the kit in OneDrive, Dropbox, Google Drive, or a synced Documents folder.</p>
      <PasswordField label="Master Password for Emergency Kit" value={masterPassword} onChange={setMasterPassword} show={show} onShow={setShow} />
      <div className="row">
        <button className="ghost" onClick={viewKit}>View Emergency Kit</button>
        <button className="ghost" onClick={saveKit}>Save Emergency Kit PDF…</button>
        <button className="ghost" onClick={openKit}>Print Emergency Kit</button>
        <button className="ghost" onClick={deleteKit}>Delete saved Emergency Kit file</button>
      </div>
      {warning && <div className="notice">{warning}</div>}
      {error && <div className="error">{error}</div>}
      {kit && (
        <div className="card-part">
          <p className="muted">Vault ID: {kit.vault_id}</p>
          <div className="secret-key">{kit.secret_key}</div>
          <button className="ghost" type="button" onClick={() => { setKit(null); setMasterPassword(""); }}>Hide Emergency Kit</button>
        </div>
      )}
      {savedPath && <p className="muted">Saved Emergency Kit file:<br />{savedPath}</p>}
    </div>
  );
}

function PasswordChangeForm({ notify, onChanged }: { notify: (m: string) => void; onChanged: () => void }) {
  const [show, setShow] = useState(false);
  const [currentPassword, setCurrentPassword] = useState("");
  const [newPassword, setNewPassword] = useState("");
  const [confirm, setConfirm] = useState("");
  const [error, setError] = useState("");
  const [strength, setStrength] = useState<PasswordStrength | null>(null);
  const [rotateVaultKey, setRotateVaultKey] = useState(false);

  useEffect(() => {
    if (!newPassword) {
      setStrength(null);
      return;
    }
    api.passwordStrength(newPassword).then(setStrength).catch(() => setStrength(null));
  }, [newPassword]);

  async function fillDiceware() {
    const phrase = await api.generateDiceware();
    setNewPassword(phrase);
    setConfirm(phrase);
    setShow(true);
  }

  async function submit() {
    setError("");
    const checked = await api.passwordStrength(newPassword);
    if (!checked.accepted) {
      setError(checked.message);
      return;
    }
    if (newPassword !== confirm) {
      setError("The new Master Password confirmation does not match.");
      return;
    }
    try {
      await api.changeMasterPassword(currentPassword, newPassword, undefined, rotateVaultKey);
      setCurrentPassword("");
      setNewPassword("");
      setConfirm("");
      setShow(false);
      setRotateVaultKey(false);
      onChanged();
      notify(rotateVaultKey
        ? "Master Password changed and the vault key was replaced. Old backups still need the old password and old vault key."
        : "Master Password changed. The vault key was re-wrapped; items were not rewritten.");
    } catch (e) {
      setError(String(e));
    }
  }

  return (
    <div className="card">
      <h3>Change Master Password</h3>
      <PasswordField label="Current Master Password" value={currentPassword} onChange={setCurrentPassword} show={show} onShow={setShow} />
      <PasswordField label="New Master Password" value={newPassword} onChange={setNewPassword} show={show} onShow={setShow} />
      <StrengthMeter strength={strength} />
      <PasswordField label="Confirm new Master Password" value={confirm} onChange={setConfirm} show={show} onShow={setShow} />
      <Check label="Change the vault key too" checked={rotateVaultKey} onChange={setRotateVaultKey} />
      <p className="muted">
        Leave this off to keep the same vault key and only wrap it with the new Master Password.
        Turn it on to create a new vault key and re-encrypt the vault. Without a new vault key, someone who has an old backup, your Secret Key, and the old Master Password can recover the vault key and open the current vault.
      </p>
      {error && <div className="error">{error}</div>}
      <div className="row">
        <button onClick={submit}>Change Master Password</button>
        <button className="ghost" type="button" onClick={fillDiceware}>Generate 6-word passphrase</button>
      </div>
      <p className="muted">A new Master Password turns Windows Hello and the USB stick off. You can turn them on again afterwards.</p>
      <p className="muted">Backups made before a Master Password change still open with the OLD Master Password. So do the copies that Ahiram keeps when you restore a backup. The button below deletes both.</p>
      <div className="row"><button className="ghost" onClick={() => api.refreshBackupsAfterPasswordChange().then(() => notify("Fresh backup created and old backups deleted")).catch((e) => setError(String(e)))}>
        Create fresh backup and delete old ones
      </button></div>
    </div>
  );
}

function StrengthMeter({ strength }: { strength: PasswordStrength | null }) {
  if (!strength) return null;
  const tone = strength.score <= 1 ? "weak" : strength.score === 2 ? "fair" : strength.score === 3 ? "strong" : "excellent";
  return (
    <div className="strength">
      <div className={`strength-bar ${tone}`}><span /></div>
      <div className="muted">{strength.label}. {strength.message}</div>
    </div>
  );
}

function ImportModal({ onClose, onImported }: { onClose: () => void; onImported: (message: string) => void }) {
  const [preview, setPreview] = useState<ImportPreview | null>(null);
  const [policy, setPolicy] = useState<DuplicatePolicy>("skip");
  const [error, setError] = useState("");
  const [csvPath, setCsvPath] = useState<string | null>(null);
  const [importedMessage, setImportedMessage] = useState("");

  async function pick() {
    setError("");
    if (!isTauri()) {
      setPreview(await api.previewSampleImport());
      return;
    }
    const path = await open({ multiple: false, filters: [{ name: "CSV", extensions: ["csv"] }] });
    if (typeof path !== "string") return;
    try {
      setCsvPath(path);
      setPreview(await api.previewImport(path));
    } catch (e) {
      setError(String(e));
    }
  }

  async function sample() {
    setError("");
    try {
      setCsvPath(null);
      setPreview(await api.previewSampleImport());
    } catch (e) {
      setError(String(e));
    }
  }

  async function commit() {
    if (!preview) return;
    try {
      const result = await api.commitImport(preview.import_id, policy);
      setImportedMessage(`${result.plaintext_csv_warning} Imported ${result.imported}, overwritten ${result.overwritten}, skipped ${result.skipped}.`);
      if (result.source_path) setCsvPath(result.source_path);
    } catch (e) {
      setError(String(e));
    }
  }

  async function deleteCsv() {
    if (!csvPath) return;
    const confirmed = await confirmDialog("Delete the plaintext CSV file now? This cannot be undone. On an SSD, delete does not guarantee forensic erasure.", { okLabel: "Delete file", danger: true });
    if (!confirmed) return;
    try {
      await api.deleteImportCsv(csvPath);
      onImported(`${importedMessage} The plaintext CSV was deleted.`);
    } catch (e) {
      setError(String(e));
    }
  }

  return (
    <Dialog
      title="Import passwords"
      onClose={onClose}
      actions={<>
        {!importedMessage && <button className="ghost" onClick={onClose}>Cancel</button>}
        {importedMessage && <button className="ghost" onClick={() => onImported(importedMessage)}>Keep CSV for now</button>}
        {!importedMessage && <button disabled={!preview} onClick={commit}>Import into vault</button>}
        {importedMessage && csvPath && <button className="danger" onClick={deleteCsv}>Delete CSV file</button>}
      </>}
    >
          <p className="muted">CSV exports stay on this PC. Review the preview before anything is written to the vault.</p>
          <div className="format-chips">
            <span>Chrome / Google</span>
            <span>Apple Passwords</span>
            <span>Microsoft Edge</span>
            <span>1Password</span>
          </div>
          <div className="notice">The CSV on disk is plaintext until you delete it. Deleting a file on an SSD does not guarantee forensic erasure.</div>
          {!importedMessage && (
            <div className="row">
              <button onClick={pick}>Choose CSV file</button>
              <button className="ghost" onClick={sample}>Preview sample CSV</button>
            </div>
          )}
          {preview && !importedMessage && (
            <div className="preview">
              <p><strong>Format:</strong> {preview.format}</p>
              <p><strong>Importable items:</strong> {preview.importable} of {preview.total}</p>
              <p><strong>Duplicates already in the vault:</strong> {preview.duplicates.length}</p>
              <ul>{preview.sample_titles.map((t) => <li key={t}>{t}</li>)}</ul>
              {preview.duplicates.length > 0 && (
                <p className="muted">Duplicate: {preview.duplicates.map((d) => d.title).join(", ")}</p>
              )}
              <Select<DuplicatePolicy> label="Duplicate handling" value={policy} onChange={setPolicy} options={[["skip", "Skip duplicates"], ["overwrite", "Overwrite duplicates"], ["keep_both", "Keep both"]]} />
            </div>
          )}
          {importedMessage && (
            <div className="preview">
              <p><strong>Warning:</strong> {importedMessage}</p>
            </div>
          )}
          {error && <div className="error">{error}</div>}
    </Dialog>
  );
}

function GeneratorModal({ onClose, notify }: { onClose: () => void; notify: (m: string) => void }) {
  const [options, setOptions] = useState<GeneratorOptions>({
    length: 20, uppercase: true, lowercase: true, numbers: true, symbols: true,
    passphrase: false, word_count: 5, separator: "-",
  });
  const [value, setValue] = useState("");

  const generate = useCallback(async () => {
    setValue(await api.generate(options));
  }, [options]);

  useEffect(() => { generate().catch(() => undefined); }, [generate]);

  const summary = useMemo(() => options.passphrase ? `${options.word_count} words` : `${options.length} characters`, [options]);

  return (
    <Dialog
      title="Password generator"
      size="small"
      onClose={onClose}
      actions={<>
        <button className="ghost" onClick={onClose}>Close</button>
        <button className="ghost" onClick={generate}>Generate</button>
        <button data-first onClick={() => api.copyGenerated(value).then(() => notify("Generated secret copied"))}>Copy</button>
      </>}
    >
        <div className="secret-key generated">{value || "…"}</div>
        <p className="muted">{summary}</p>
        <Check label="Memorable passphrase" checked={options.passphrase} onChange={(passphrase) => setOptions({ ...options, passphrase })} />
        {options.passphrase ? (
          <NumberField label="Word count" min={3} max={12} value={options.word_count} onChange={(word_count) => setOptions({ ...options, word_count })} />
        ) : (
          <>
            <NumberField label="Length" min={8} max={128} value={options.length} onChange={(length) => setOptions({ ...options, length })} />
            <div className="pair">
              <Check label="Uppercase" checked={options.uppercase} onChange={(uppercase) => setOptions({ ...options, uppercase })} />
              <Check label="Lowercase" checked={options.lowercase} onChange={(lowercase) => setOptions({ ...options, lowercase })} />
              <Check label="Numbers" checked={options.numbers} onChange={(numbers) => setOptions({ ...options, numbers })} />
              <Check label="Symbols" checked={options.symbols} onChange={(symbols) => setOptions({ ...options, symbols })} />
            </div>
          </>
        )}
    </Dialog>
  );
}

function QuickSearchOverlay({
  items, onClose, onOpen, notify,
}: {
  items: ItemSummary[];
  onClose: () => void;
  onOpen: (id: string) => void;
  notify: (m: string) => void;
}) {
  const [query, setQuery] = useState("");
  const [active, setActive] = useState(0);
  const inputRef = useRef<HTMLInputElement>(null);
  const results = useMemo(() => {
    const q = query.trim().toLowerCase();
    const list = !q ? items : items.filter((item) => `${item.title} ${item.subtitle} ${item.url} ${item.tags.join(" ")}`.toLowerCase().includes(q));
    return list.slice(0, 8);
  }, [items, query]);

  useEffect(() => { inputRef.current?.focus(); }, []);
  useEffect(() => { setActive(0); }, [query]);

  async function copyPassword(item: ItemSummary) {
    if (item.category === "login") {
      await api.copySecret(item.id, "password");
      notify("Password copied. Clipboard clears shortly if unchanged.");
    } else {
      onOpen(item.id);
    }
  }

  return (
    <div className="qs-backdrop" onClick={onClose}>
      <div className="qs-panel" onClick={(e) => e.stopPropagation()}>
        <input
          ref={inputRef}
          className="qs-input"
          placeholder="Search Ahiram"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={(e) => {
            if (e.key === "ArrowDown") {
              e.preventDefault();
              setActive((n) => Math.min(results.length - 1, n + 1));
            } else if (e.key === "ArrowUp") {
              e.preventDefault();
              setActive((n) => Math.max(0, n - 1));
            } else if (e.key === "Enter" && results[active]) {
              e.preventDefault();
              if (e.ctrlKey) onOpen(results[active].id);
              else copyPassword(results[active]);
            } else if (e.key === "Escape") {
              onClose();
            }
          }}
        />
        <div className="qs-results">
          {results.length === 0 && <div className="empty">No matching items.</div>}
          {results.map((item, index) => (
            <button
              key={item.id}
              className={`qs-row ${index === active ? "active" : ""}`}
              onMouseEnter={() => setActive(index)}
              onClick={() => onOpen(item.id)}
            >
              <div className="item-icon"><CategoryIcon category={item.category} /></div>
              <div>
                <div className="item-title">{item.title}</div>
                <div className="item-sub">{item.subtitle}</div>
              </div>
              <span className="muted">{CATEGORY_LABEL[item.category]}</span>
            </button>
          ))}
        </div>
        <div className="qs-hint">Enter copies a login password · Ctrl+Enter opens the item · Esc closes</div>
      </div>
    </div>
  );
}

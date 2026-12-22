import { useCallback, useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import { listen } from "@tauri-apps/api/event";
import { confirm as confirmDialog, open, save } from "@tauri-apps/plugin-dialog";
import { api, isDemoPreview, isTauri } from "./api";
import { CategoryIcon, IconImport, IconLock, IconMoon, IconPlus, IconSearch, IconSettings, IconShield, IconStar, IconSun, IconVault } from "./icons";
import {
  type AppSettings,
  type BackupHealth,
  type BackupInfo,
  type Category,
  type CreateVaultResult,
  type DuplicatePolicy,
  type GeneratorOptions,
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
};

function loadTheme(): ThemeName {
  const stored = localStorage.getItem("strongbox-theme");
  if (stored === "dark" || stored === "light") return stored;
  return window.matchMedia("(prefers-color-scheme: dark)").matches ? "dark" : "light";
}

export default function App() {
  const [ready, setReady] = useState(false);
  const [desktop, setDesktop] = useState(true);
  const [status, setStatus] = useState<VaultStatus | null>(null);
  const [error, setError] = useState("");
  const [restoreError, setRestoreError] = useState("");
  const [theme, setTheme] = useState<ThemeName>(loadTheme);

  useEffect(() => {
    document.documentElement.dataset.theme = theme;
    localStorage.setItem("strongbox-theme", theme);
  }, [theme]);

  useEffect(() => {
    const mica = Boolean(status?.os?.mica_supported);
    document.documentElement.dataset.mica = mica ? "on" : "off";
  }, [status]);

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

  if (!ready) {
    return <div className="app-frame">{banner}<div className="center-screen">Opening Strongbox…</div></div>;
  }
  if (!desktop) {
    return (
      <div className="app-frame">
        {banner}
        <div className="center-screen card-panel">
          <div className="brand-lockup">
            <div className="brand-mark"><IconVault size={18} /></div>
            <div className="brand">Strongbox</div>
          </div>
          <h1>Windows desktop app</h1>
          <p className="muted">Launch Strongbox with <code>npm run tauri dev</code> or the installed Windows program. This window is the local vault, not a website.</p>
        </div>
      </div>
    );
  }
  if (!status) {
    return <div className="app-frame">{banner}<div className="center-screen">{error || "Could not read vault status."}</div></div>;
  }
  if (!status.initialized) {
    return <div className="app-frame">{banner}<SetupScreen onDone={refreshStatus} /></div>;
  }
  if (status.locked) {
    return <div className="app-frame">{banner}<UnlockScreen status={status} restoreError={restoreError} onUnlocked={async () => { setRestoreError(""); return refreshStatus(); }} /></div>;
  }
  return <div className="app-frame">{banner}<VaultApp status={status} onLocked={refreshStatus} onRestoreFailed={async (reason) => { setRestoreError(reason); return refreshStatus(); }} theme={theme} onTheme={setTheme} /></div>;
}

/** Password box with a Show button that stays. The one built into WebView2 goes away when the box loses focus. */
function PasswordField({ label, value, onChange, show, onShow, ...input }: {
  label: string; value: string; onChange: (value: string) => void; show: boolean; onShow: (show: boolean) => void;
  autoFocus?: boolean; onKeyDown?: (e: React.KeyboardEvent<HTMLInputElement>) => void;
}) {
  return (
    <div className="password-field">
      <label>{label}
        <input {...input} type={show ? "text" : "password"} autoComplete="off" spellCheck={false} value={value} onChange={(e) => onChange(e.target.value)} />
      </label>
      <button className="ghost" type="button" aria-label={`${show ? "Hide" : "Show"} ${label}`} onClick={() => onShow(!show)}>{show ? "Hide" : "Show"}</button>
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
    const checked = strength ?? await api.passwordStrength(password);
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
        defaultPath: "Strongbox-Emergency-Kit.pdf",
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
          <div className="brand-lockup">
            <div className="brand-mark"><IconVault size={18} /></div>
            <div className="brand">Emergency Kit</div>
          </div>
          <h1>Save your Secret Key</h1>
          <p className="muted">Print this Secret Key and keep it offline with your Emergency Kit. You need it with your Master Password to restore the vault on a new PC.</p>
          <div className="notice"><strong>If you lose both the Master Password and this Secret Key, the vault is permanently unrecoverable.</strong> Strongbox cannot reset it.</div>
          <div className="secret-key">{created.secret_key}</div>
          <p className="muted">Vault ID: {created.vault_id}</p>
          <p className="muted">Strongbox does not leave a plaintext Emergency Kit on disk unless you save or print one. After printing, delete the file. Stolen-laptop protection uses your Windows login, DPAPI, and this Master Password. It does not depend on BitLocker. Windows 10 Home often has no BitLocker.</p>
          {kitPath && <p className="muted">Saved as one PDF:<br />{kitPath}</p>}
          <p className="muted">Do not save the Emergency Kit in OneDrive, Dropbox, Google Drive, or a synced Documents folder.</p>
          {error && <div className="error">{error}</div>}
          <label className="check">
            <input type="checkbox" checked={savedKit} onChange={(e) => setSavedKit(e.target.checked)} />
            I have saved my Secret Key and Emergency Kit offline.
          </label>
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
        <div className="brand-lockup">
          <div className="brand-mark"><IconVault size={18} /></div>
          <div>
            <div className="brand">Strongbox</div>
            <div className="sidebar-os">Windows 10 and Windows 11</div>
          </div>
        </div>
        <h1>Create your vault</h1>
        <p className="muted">Your Master Password never leaves this PC. Strongbox also generates a Secret Key for the Emergency Kit. Everything stays offline.</p>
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
      filters: [{ name: "Strongbox backup or encrypted export", extensions: ["db", "sbx"] }],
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
    const confirmed = await confirmDialog("Restore this backup onto this PC? Strongbox checks the Secret Key and Master Password before writing the vault.");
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
        <div className="brand-lockup">
          <div className="brand-mark"><IconVault size={18} /></div>
          <div>
            <div className="brand">Strongbox</div>
            <div className="sidebar-os">Restore on this PC</div>
          </div>
        </div>
        <h1>Restore from backup</h1>
        <p className="muted">Choose a .db backup or a .sbx encrypted export, then enter the Secret Key from your Emergency Kit and the Master Password. Strongbox checks that they open the file before saving the Secret Key on this PC.</p>
        <button className="ghost" type="button" onClick={pickBackup}>{path ? "Choose a different backup" : "Choose backup file"}</button>
        {path && <p className="muted">{path}</p>}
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

  useEffect(() => {
    api.storedSecretKeyAvailable().then((ok) => setNeedSecret(!ok)).catch(() => setNeedSecret(true));
  }, []);

  if (restoring) {
    return <RestoreScreen onCancel={() => setRestoring(false)} onDone={onUnlocked} />;
  }

  const showSecret = needSecret || differentSecret;

  async function unlock() {
    setBusy(true);
    setError("");
    try {
      await api.unlock(password, showSecret ? secretKey : undefined);
      await onUnlocked();
    } catch (e) {
      setError(String(e));
    } finally {
      setBusy(false);
    }
  }

  return (
    <div className="center-screen">
      <div className="auth-card">
        <div className="brand-lockup">
          <div className="brand-mark"><IconLock size={18} /></div>
          <div>
            <div className="brand">Strongbox</div>
            <div className="sidebar-os">{status.vault_id ? `Vault ${status.vault_id}` : "Local encrypted vault"}</div>
          </div>
        </div>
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
        {status.os?.notice && <div className="notice">{status.os.notice}</div>}
        {status.restore_recovery_notice && <div className="notice">{status.restore_recovery_notice}</div>}
        {restoreError && <div className="error">{restoreError}</div>}
        {error && <div className="error">{error}</div>}
        <button disabled={busy} onClick={unlock}>{busy ? "Unlocking…" : "Unlock"}</button>
        <button className="ghost" type="button" onClick={() => setRestoring(true)}>Restore from backup</button>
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
  const [toast, setToast] = useState("");
  const [health, setHealth] = useState<BackupHealth | null>(null);
  const searchRef = useRef<HTMLInputElement>(null);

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
          <div className="brand-mark"><IconVault size={18} /></div>
          <div>
            <strong>Strongbox</strong>
            <div className="sidebar-os">{status.os?.os_name || "Windows"} · Offline</div>
          </div>
          <button className="theme-btn" title="Toggle theme" onClick={() => onTheme(theme === "light" ? "dark" : "light")}>
            {theme === "light" ? <IconMoon /> : <IconSun />}
          </button>
        </div>
        <button className="primary-btn" onClick={() => setEditing(emptyEdit("login"))}><IconPlus size={15} /> New Item</button>
        <button className="ghost-btn" onClick={() => setShowImport(true)}><IconImport size={15} /> Import</button>
        <button className="ghost-btn" onClick={() => setShowQuickSearch(true)}><IconSearch size={15} /> Quick Search</button>
        <nav>
          <NavBtn active={view.kind === "all"} onClick={() => setView({ kind: "all" })} icon={<IconVault size={15} />}>All Items</NavBtn>
          <NavBtn active={view.kind === "favorites"} onClick={() => setView({ kind: "favorites" })} icon={<IconStar size={15} />}>Favorites</NavBtn>
          <div className="nav-label">Categories</div>
          {(Object.keys(CATEGORY_LABEL) as Category[]).map((category) => (
            <NavBtn
              key={category}
              active={view.kind === "category" && view.category === category}
              onClick={() => setView({ kind: "category", category })}
              icon={<CategoryIcon category={category} size={15} />}
            >
              {CATEGORY_LABEL[category]}
            </NavBtn>
          ))}
          <div className="nav-label">Tags</div>
          {tags.length === 0 && <div className="muted pad">No tags yet</div>}
          {tags.map((tag) => (
            <NavBtn key={tag} active={view.kind === "tag" && view.tag === tag} onClick={() => setView({ kind: "tag", tag })}>
              {tag}
            </NavBtn>
          ))}
        </nav>
        <div className="sidebar-tools">
          <div className="nav-label">Tools</div>
          <NavBtn active={view.kind === "watchtower"} onClick={() => setView({ kind: "watchtower" })} icon={<IconShield size={15} />}>Watchtower</NavBtn>
          <NavBtn active={false} onClick={() => setShowGenerator(true)} icon={<IconLock size={15} />}>Password Generator</NavBtn>
          <NavBtn active={view.kind === "trash"} onClick={() => setView({ kind: "trash" })} icon={<IconLock size={15} />}>Trash</NavBtn>
          <NavBtn active={view.kind === "settings"} onClick={() => setView({ kind: "settings" })} icon={<IconSettings size={15} />}>Settings / Backup</NavBtn>
          <button className="lock-btn" onClick={lockNow}><IconLock size={15} /> Lock</button>
        </div>
      </aside>

      {view.kind === "watchtower" ? (
        <WatchtowerPane onOpen={(id) => { setView({ kind: "all" }); setSelectedId(id); }} />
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
              <div className="search-wrap">
                <IconSearch size={15} />
                <input
                  ref={searchRef}
                  className="search"
                  placeholder="Search titles, usernames, sites"
                  value={query}
                  onChange={(e) => setQuery(e.target.value)}
                />
              </div>
            </div>
            <div className="item-list">
              {allItems.length === 0 && (
                <div className="empty">
                  <p>This vault is empty.</p>
                  <button onClick={() => api.seedDemoItems().then(() => refresh()).then(() => notify("Sample items added"))}>Load sample items</button>
                </div>
              )}
              {allItems.length > 0 && items.length === 0 && <div className="empty">No items in this view.</div>}
              {items.map((item) => (
                <button
                  key={item.id}
                  className={`item-row ${selectedId === item.id ? "active" : ""}`}
                  onClick={() => { setEditing(null); setSelectedId(item.id); }}
                >
                  <div className="item-icon"><CategoryIcon category={item.category} /></div>
                  <div>
                    <div className="item-title">{item.title}{item.favorite ? <span className="fav">★</span> : null}</div>
                    <div className="item-sub">{item.unreadable ? (item.error || "Unreadable item") : (item.subtitle || CATEGORY_LABEL[item.category])}</div>
                  </div>
                  {item.unreadable ? <span className="muted">Error</span> : item.has_totp ? <span className="muted">2FA</span> : <span />}
                </button>
              ))}
            </div>
          </section>
          <section className="detail-pane">
            {editing ? (
              <ItemEditor
                item={editing}
                onCancel={() => setEditing(null)}
                onSaved={async (saved) => {
                  setEditing(null);
                  setSelectedId(saved.id);
                  setSelected(saved);
                  await refresh();
                  notify("Item saved");
                }}
              />
            ) : selected ? (
              selected && items.find((i) => i.id === selected.id)?.unreadable ? (
                <div className="error">This item could not be read. Strongbox will not open it as a blank editable item.</div>
              ) : (
              <ItemDetail
                item={selected}
                totpEnabled={totpEnabled}
                notify={notify}
                onEdit={async () => {
                  if (items.find((i) => i.id === selected.id)?.unreadable) return;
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
              <div className="empty detail-empty">Select an item, or create a new one.</div>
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
      {showGenerator && <GeneratorModal onClose={() => setShowGenerator(false)} notify={notify} />}
      {showQuickSearch && (
        <QuickSearchOverlay
          items={allItems}
          onClose={() => setShowQuickSearch(false)}
          onOpen={(id) => {
            setShowQuickSearch(false);
            setView({ kind: "all" });
            setSelectedId(id);
          }}
          notify={notify}
        />
      )}
      {toast && <div className="toast">{toast}</div>}
    </div>
    </>
  );
}

function NavBtn({ active, onClick, children, icon }: { active: boolean; onClick: () => void; children: ReactNode; icon?: ReactNode }) {
  return <button className={`nav-btn ${active ? "active" : ""}`} onClick={onClick}>{icon}{children}</button>;
}

function ItemDetail({
  item, totpEnabled, notify, onEdit, onDeleted, onChanged,
}: {
  item: ItemDetailView;
  totpEnabled: boolean;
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
            if (!(await confirmDialog("Move this item to Trash? You can restore it for 30 days."))) return;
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
              <p className="honesty">The TOTP seed lives in this same vault. It helps against a stolen website password, not against someone who already unlocked Strongbox.</p>
            </div>
          )}
        </>
      )}

      {item.category === "card" && (
        <>
          <Field label="Cardholder" value={item.cardholder} onCopy={() => undefined} />
          {item.has_card_number && <SecretField label="Card number" value={revealed.card_number} onToggle={() => reveal("card_number")} onCopy={() => copy("card_number", "Card number", true)} />}
          <Field label="Expiry" value={item.card_expiry} onCopy={() => undefined} />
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

function emptyEdit(category: Category = "login"): ItemEditView {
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
  };
}

function SecretEditField({
  label, itemId, field, present, value, removed, multiline, onChange, onRemove, onKeep,
}: {
  label: string;
  itemId: string;
  field: string;
  present: boolean;
  value: string | null;
  removed: boolean;
  multiline?: boolean;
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
        <div className="row">
          {multiline ? (
            <textarea value={value ?? ""} onChange={(e) => onChange(e.target.value)} />
          ) : (
            <input value={value ?? ""} onChange={(e) => onChange(e.target.value)} />
          )}
          {present && itemId && (
            <button className="ghost" type="button" onClick={onKeep}>Keep the old one</button>
          )}
        </div>
      )}
    </div>
  );
}

function ItemEditor({ item, onCancel, onSaved }: { item: ItemEditView; onCancel: () => void; onSaved: (item: ItemDetailView) => void }) {
  const [draft, setDraft] = useState<ItemEditView>(item);
  // Kept as typed, so a comma can be entered. Split into tags only when saving.
  const [tagText, setTagText] = useState(item.tags.join(", "));
  const [secrets, setSecrets] = useState<ItemSecretPatch>({});
  const [removed, setRemoved] = useState<Record<string, boolean>>({});
  const [error, setError] = useState("");
  const set = (patch: Partial<ItemEditView>) => setDraft((d) => ({ ...d, ...patch }));
  const setSecret = (key: keyof ItemSecretPatch, value: string | null) => {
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
      <h2>{draft.id ? "Edit item" : "New item"}</h2>
      <label>Category
        <select value={draft.category} onChange={(e) => set({ category: e.target.value as Category })}>
          <option value="login">Login</option>
          <option value="card">Payment Card</option>
          <option value="api_key">API Key / License</option>
          <option value="note">Secure Note</option>
        </select>
      </label>
      <label>Title<input value={draft.title} onChange={(e) => set({ title: e.target.value })} /></label>
      {draft.category === "login" && (
        <>
          <label>Username<input value={draft.username} onChange={(e) => set({ username: e.target.value })} /></label>
          <SecretEditField label="Password" itemId={draft.id} field="password" present={draft.has_password} value={secrets.password ?? null} removed={Boolean(removed.password)} onChange={(v) => setSecret("password", v)} onRemove={() => removeSecret("password")} onKeep={() => keepSecret("password")} />
          <button className="ghost" type="button" onClick={fillGenerated}>Generate</button>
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
        <input value={tagText} onChange={(e) => setTagText(e.target.value)} />
      </label>
      <label className="check">
        <input type="checkbox" checked={draft.favorite} onChange={(e) => set({ favorite: e.target.checked })} />
        Favorite
      </label>
      {error && <div className="error">{error}</div>}
      <div className="row">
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
    const reusedItems = report.reused.reduce((sum, group) => sum + group.count, 0);
    const issues = report.weak.length * 12 + report.short.length * 6 + reusedItems * 10 + report.missing_totp.length * 4;
    return Math.max(8, Math.min(100, 100 - issues));
  }, [report]);
  if (!report) return <section className="full-pane">Checking password health…</section>;
  const scoreColor = score >= 80 ? "var(--ok)" : score >= 55 ? "var(--warn)" : "var(--danger)";
  return (
    <section className="full-pane">
      <div className="watchtower-hero">
        <div className="score-ring" style={{ ["--score" as string]: score, ["--score-color" as string]: scoreColor }}>
          <div>
            <strong>{score}</strong>
            <span>Health</span>
          </div>
        </div>
        <div>
          <div className="eyebrow">Watchtower</div>
          <h2>Password health</h2>
          <p className="muted">A calm check of weak, short, reused, and missing 2FA logins in this vault. {total} logins scanned. This is guidance, not a breach monitor.</p>
        </div>
      </div>
      <div className="metric-grid">
        <MetricCard label="Weak" value={report.weak.length} tone={report.weak.length ? "bad" : "ok"} />
        <MetricCard label="Short" value={report.short.length} tone={report.short.length ? "warn" : "ok"} />
        <MetricCard label="Reused groups" value={report.reused.length} tone={report.reused.length ? "bad" : "ok"} />
        <MetricCard label="Missing 2FA" value={report.missing_totp.length} tone={report.missing_totp.length ? "warn" : "ok"} />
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
      <HealthGroup title="Logins without 2FA" items={report.missing_totp} onOpen={onOpen} />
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

  const reload = useCallback(async () => {
    setSettings(await api.getSettings());
    setBackups(await api.listBackups());
    setHealth(await api.backupHealth());
  }, []);

  useEffect(() => { reload().catch((e) => notify(String(e))); }, [reload, notify]);

  if (!settings) return <section className="full-pane">Loading settings…</section>;

  return (
    <section className="full-pane">
      <h2>Settings, Backups & Export</h2>
      <p className="muted">Vault folder: {status.data_dir}</p>
      {actionError && <div className="error">{actionError}</div>}
      {status.os?.notice && <div className="notice">{status.os.notice}</div>}
      <div className="notice">
        Stolen-laptop model: Windows login + DPAPI Secret Key + Master Password. BitLocker is helpful when present, but Strongbox does not depend on it. Windows 10 Home often has no BitLocker. Strongbox does not claim to survive malware running as you.
      </div>
      {health?.warnings.map((warning) => <div key={warning} className="notice">{warning}</div>)}
      <label>Auto-lock after minutes
        <input type="number" min={1} value={settings.auto_lock_minutes}
          onChange={(e) => setSettings({ ...settings, auto_lock_minutes: Number(e.target.value) })} />
      </label>
      <label>Clipboard clear seconds
        <input type="number" min={5} value={settings.clipboard_clear_seconds}
          onChange={(e) => setSettings({ ...settings, clipboard_clear_seconds: Number(e.target.value) })} />
      </label>
      <label>Quick-search shortcut
        <input value={settings.quick_search_shortcut}
          onChange={(e) => setSettings({ ...settings, quick_search_shortcut: e.target.value })} />
      </label>
      <label className="check">
        <input
          type="checkbox"
          checked={settings.totp_enabled}
          onChange={(e) => {
            const enabled = e.target.checked;
            setSettings({ ...settings, totp_enabled: enabled });
            setTotpWarning(enabled);
          }}
        />
        Enable two-factor (TOTP) codes
      </label>
      {totpWarning && (
        <div className="notice">
          Do not store 2FA codes for your email or bank in the same vault as those passwords. If this vault is unlocked, both secrets are available together.
        </div>
      )}
      <label>Primary backup folder
        <input value={settings.backup_primary_dir} placeholder="Default vault backups folder"
          onChange={(e) => setSettings({ ...settings, backup_primary_dir: e.target.value })} />
      </label>
      <label>Secondary / unplugged backup folder
        <input value={settings.backup_secondary_dir} placeholder="USB or offline drive folder"
          onChange={(e) => setSettings({ ...settings, backup_secondary_dir: e.target.value })} />
      </label>
      <label>Keep last backups
        <input type="number" min={14} value={settings.backup_keep}
          onChange={(e) => setSettings({ ...settings, backup_keep: Number(e.target.value) })} />
      </label>
      <p className="muted">Default global shortcut is Ctrl+Shift+Space. Saving settings re-registers it immediately. Ctrl+K also opens Quick Search inside the app.</p>
      <div className="row">
        <button onClick={() => api.updateSettings(settings).then(() => notify("Settings saved"))}>Save settings</button>
      </div>

      <EmergencyKitSettings notify={notify} />

      <h3>Change Master Password</h3>
      <PasswordChangeForm notify={notify} />

      <h3>Encrypted backups</h3>
      <p className="muted">Keep a backup off this disk if you can, for example a USB drive. Restore on a new PC needs the Secret Key and Master Password.</p>
      <div className="row">
        <button onClick={() => {
          setActionError("");
          api.createBackup().then(() => reload()).then(() => notify("Primary backup created and verified")).catch((e) => setActionError(String(e)));
        }}>Create primary backup</button>
        <button className="ghost" onClick={() => api.createSecondaryBackup().then(() => reload()).then(() => notify("Secondary backup created")).catch((e) => notify(String(e)))}>Update secondary backup</button>
        <button className="ghost" onClick={async () => {
          if (!isTauri()) return;
          const path = await save({ defaultPath: "strongbox-export.sbx", filters: [{ name: "Strongbox encrypted export", extensions: ["sbx"] }] });
          if (path) {
            const result = await api.exportEncrypted(path);
            notify(result.warning);
          }
        }}>Export encrypted archive</button>
        <button className="ghost" onClick={async () => {
          if (!(await confirmDialog("Export a PLAIN CSV? This file is unencrypted and contains every password."))) return;
          if (!isTauri()) return;
          const path = await save({ defaultPath: "strongbox-export.csv", filters: [{ name: "CSV", extensions: ["csv"] }] });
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
              window.alert(result.warning);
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
          const confirmed = await confirmDialog("Restore will replace the current vault. Strongbox keeps a dated safety copy of the vault being replaced. Continue?");
          if (!confirmed) return;
          onRestore();
        }}>Restore backup…</button>
      </div>
      {backups.map((b) => (
        <div key={b.path} className="health-row">
          <span>{b.file_name}</span>
          <span className="muted">{Math.round(b.size_bytes / 1024)} KB</span>
        </div>
      ))}
    </section>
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
        defaultPath: "Strongbox-Emergency-Kit.pdf",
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
    <div className="preview">
      <h3>Emergency Kit</h3>
      <p className="muted">Re-enter your Master Password to view, save, or print the Emergency Kit again. Strongbox saves one PDF to a folder you choose.</p>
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
        <div>
          <p className="muted">Vault ID: {kit.vault_id}</p>
          <div className="secret-key">{kit.secret_key}</div>
          <button className="ghost" type="button" onClick={() => { setKit(null); setMasterPassword(""); }}>Hide Emergency Kit</button>
        </div>
      )}
      {savedPath && <p className="muted">Saved Emergency Kit file:<br />{savedPath}</p>}
    </div>
  );
}

function PasswordChangeForm({ notify }: { notify: (m: string) => void }) {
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
    const checked = strength ?? await api.passwordStrength(newPassword);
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
      notify(rotateVaultKey
        ? "Master Password changed and the vault key was replaced. Old backups still need the old password and old vault key."
        : "Master Password changed. The vault key was re-wrapped; items were not rewritten.");
    } catch (e) {
      setError(String(e));
    }
  }

  return (
    <div className="preview">
      <PasswordField label="Current Master Password" value={currentPassword} onChange={setCurrentPassword} show={show} onShow={setShow} />
      <PasswordField label="New Master Password" value={newPassword} onChange={setNewPassword} show={show} onShow={setShow} />
      <StrengthMeter strength={strength} />
      <button className="ghost" type="button" onClick={fillDiceware}>Generate 6-word passphrase</button>
      <PasswordField label="Confirm new Master Password" value={confirm} onChange={setConfirm} show={show} onShow={setShow} />
      <label className="check">
        <input type="checkbox" checked={rotateVaultKey} onChange={(e) => setRotateVaultKey(e.target.checked)} />
        Change the vault key too
      </label>
      <p className="muted">
        Leave this off to keep the same vault key and only wrap it with the new Master Password.
        Turn it on to create a new vault key and re-encrypt the vault. Without a new vault key, someone who has an old backup, your Secret Key, and the old Master Password can recover the vault key and open the current vault.
      </p>
      {error && <div className="error">{error}</div>}
      <button onClick={submit}>Change Master Password</button>
      <p className="muted">Backups made before a Master Password change still open with the OLD Master Password.</p>
      <button className="ghost" onClick={() => api.refreshBackupsAfterPasswordChange().then(() => notify("Fresh backup created and old backups deleted")).catch((e) => setError(String(e)))}>
        Create fresh backup and delete old ones
      </button>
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

  useEffect(() => {
    const onKey = (event: KeyboardEvent) => {
      if (event.key === "Escape") onClose();
    };
    window.addEventListener("keydown", onKey);
    return () => window.removeEventListener("keydown", onKey);
  }, [onClose]);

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
    const confirmed = await confirmDialog("Delete the plaintext CSV file now? This cannot be undone. On an SSD, delete does not guarantee forensic erasure.");
    if (!confirmed) return;
    try {
      await api.deleteImportCsv(csvPath);
      onImported(`${importedMessage} The plaintext CSV was deleted.`);
    } catch (e) {
      setError(String(e));
    }
  }

  return (
    <div className="modal-backdrop">
      <div className="modal">
        <div className="modal-body">
          <div className="eyebrow">Import</div>
          <h2>Bring passwords in</h2>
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
              <label>Duplicate handling
                <select value={policy} onChange={(e) => setPolicy(e.target.value as DuplicatePolicy)}>
                  <option value="skip">Skip duplicates</option>
                  <option value="overwrite">Overwrite duplicates</option>
                  <option value="keep_both">Keep both</option>
                </select>
              </label>
            </div>
          )}
          {importedMessage && (
            <div className="preview">
              <p><strong>Warning:</strong> {importedMessage}</p>
            </div>
          )}
          {error && <div className="error">{error}</div>}
        </div>
        <div className="row modal-actions">
          {!importedMessage && <button disabled={!preview} onClick={commit}>Import into vault</button>}
          {importedMessage && csvPath && <button className="danger" onClick={deleteCsv}>Delete CSV file</button>}
          {importedMessage && <button className="ghost" onClick={() => onImported(importedMessage)}>Keep CSV for now</button>}
          {!importedMessage && <button className="ghost" onClick={onClose}>Cancel</button>}
        </div>
      </div>
    </div>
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
    <div className="modal-backdrop">
      <div className="modal">
        <div className="eyebrow">Generator</div>
        <h2>Password generator</h2>
        <div className="secret-key">{value || "…"}</div>
        <p className="muted">{summary}</p>
        <label className="check">
          <input type="checkbox" checked={options.passphrase} onChange={(e) => setOptions({ ...options, passphrase: e.target.checked })} />
          Memorable passphrase
        </label>
        {options.passphrase ? (
          <label>Word count
            <input type="number" min={3} max={12} value={options.word_count} onChange={(e) => setOptions({ ...options, word_count: Number(e.target.value) })} />
          </label>
        ) : (
          <>
            <label>Length
              <input type="number" min={8} max={128} value={options.length} onChange={(e) => setOptions({ ...options, length: Number(e.target.value) })} />
            </label>
            <label className="check"><input type="checkbox" checked={options.uppercase} onChange={(e) => setOptions({ ...options, uppercase: e.target.checked })} /> Uppercase</label>
            <label className="check"><input type="checkbox" checked={options.lowercase} onChange={(e) => setOptions({ ...options, lowercase: e.target.checked })} /> Lowercase</label>
            <label className="check"><input type="checkbox" checked={options.numbers} onChange={(e) => setOptions({ ...options, numbers: e.target.checked })} /> Numbers</label>
            <label className="check"><input type="checkbox" checked={options.symbols} onChange={(e) => setOptions({ ...options, symbols: e.target.checked })} /> Symbols</label>
          </>
        )}
        <div className="row">
          <button onClick={generate}>Generate</button>
          <button className="ghost" onClick={() => api.copyGenerated(value).then(() => notify("Generated secret copied"))}>Copy</button>
          <button className="ghost" onClick={onClose}>Close</button>
        </div>
      </div>
    </div>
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
          placeholder="Search Strongbox"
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

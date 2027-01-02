use std::fs;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Emitter, Manager, State};
use tauri_plugin_global_shortcut::GlobalShortcutExt;

use zeroize::Zeroizing;

use crate::browser::{Browser, ChromeStatus};
use crate::assistant::Kind;
use crate::error::{AppError, AppResult};
use crate::generator;
use crate::hello::{self, Way};
use crate::models::*;
use crate::stick;
use crate::vault::{delete_plaintext_csv, SharedVault};

pub struct AppState {
    pub vault: Arc<SharedVault>,
}

#[tauri::command]
pub fn vault_status(state: State<AppState>) -> AppResult<VaultStatus> {
    state.vault.lock().status()
}

#[tauri::command]
pub fn create_vault(state: State<AppState>, master_password: String) -> AppResult<CreateVaultResult> {
    let master_password = Zeroizing::new(master_password);
    state.vault.lock().create_vault(&master_password)
}

#[tauri::command]
pub fn unlock_vault(state: State<AppState>, master_password: String, secret_key: Option<String>) -> AppResult<VaultStatus> {
    let master_password = Zeroizing::new(master_password);
    let secret_key = secret_key.map(Zeroizing::new);
    let mut vault = state.vault.lock();
    vault.unlock(&master_password, secret_key.as_ref().map(|value| value.as_str()))?;
    vault.status()
}

/// Whether this PC can open the vault with a face, fingerprint or PIN, and whether that is on.
#[tauri::command(async)]
pub fn hello_status(state: State<AppState>) -> AppResult<HelloStatus> {
    let dir = state.vault.lock().data_dir.clone();
    let ready = hello::check_pc(Way::Hello);
    Ok(HelloStatus {
        available: ready.is_ok(),
        enabled: hello::is_on(&dir, Way::Hello),
        message: ready.err().map(|err| err.to_string()).unwrap_or_default(),
    })
}

// The next two wait for the person, so they must not hold the vault meanwhile: it still has to lock by itself.
// The same goes for a slow USB stick or security chip.
#[tauri::command(async)]
pub fn hello_turn_on(state: State<AppState>, master_password: String) -> AppResult<()> {
    let master_password = Zeroizing::new(master_password);
    hello::check_pc(Way::Hello)?;
    let ticket = state.vault.lock().begin_hello_setup(Way::Hello, &master_password)?;
    hello::create_key(&ticket)?;
    let signature = hello::sign(&ticket)?;
    state.vault.lock().finish_hello_setup(&ticket, &signature)
}

#[tauri::command(async)]
pub fn hello_unlock(state: State<AppState>) -> AppResult<VaultStatus> {
    let ticket = state.vault.lock().begin_hello_unlock(Way::Hello)?;
    let signature = hello::sign(&ticket)?;
    let mut vault = state.vault.lock();
    vault.finish_hello_unlock(&ticket, &signature)?;
    vault.status()
}

#[tauri::command(async)]
pub fn hello_turn_off(state: State<AppState>) -> AppResult<()> {
    state.vault.lock().turn_off_hello(Way::Hello)
}

/// One at a time, or the second one would read a code that the first one is just replacing.
static STICK_IN_USE: parking_lot::Mutex<()> = parking_lot::Mutex::new(());

#[tauri::command(async)]
pub fn stick_status(state: State<AppState>) -> AppResult<StickStatus> {
    let dir = state.vault.lock().data_dir.clone();
    let ready = hello::check_pc(Way::Stick);
    Ok(StickStatus {
        available: ready.is_ok(),
        enabled: hello::is_on(&dir, Way::Stick),
        message: ready.err().map(|err| err.to_string()).unwrap_or_default(),
        behind: hello::stick_is_behind(&dir),
    })
}

/// The USB sticks that could be used as a key.
#[tauri::command(async)]
pub fn stick_list() -> Vec<StickChoice> {
    stick::drives().into_iter().map(|drive| StickChoice { root: drive.root.display().to_string(), label: drive.label }).collect()
}

#[tauri::command(async)]
pub fn stick_turn_on(state: State<AppState>, master_password: String, stick_root: String) -> AppResult<()> {
    let master_password = Zeroizing::new(master_password);
    hello::check_pc(Way::Stick)?;
    let _only = STICK_IN_USE.lock();
    let mut ticket = state.vault.lock().begin_hello_setup(Way::Stick, &master_password)?;
    let drive = stick::drives().into_iter().find(|drive| drive.root.display().to_string() == stick_root);
    let drive = drive.ok_or_else(|| AppError::msg("That USB stick is no longer plugged in."))?;
    let fresh = stick::StickSecret::new(&drive, &stick::new_id(), 0);
    hello::create_key(&ticket)?;
    let signature = hello::sign(&ticket)?;
    fresh.write()?;
    ticket.stick = vec![fresh];
    state.vault.lock().finish_hello_setup(&ticket, &signature)
}

#[tauri::command(async)]
pub fn stick_unlock(state: State<AppState>) -> AppResult<VaultStatus> {
    if crate::session::workstation_locked() {
        return Err(AppError::msg("Unlock Windows first"));
    }
    let _only = STICK_IN_USE.lock();
    let (mut ticket, dir) = {
        let vault = state.vault.lock();
        (vault.begin_hello_unlock(Way::Stick)?, vault.data_dir.clone())
    };
    let id = hello::stick_id(&dir).unwrap_or_default();
    // A stick that was just plugged in can need a moment until it can be read without mistakes.
    for tries_left in (0..10).rev() {
        let drives = stick::drives();
        match hello::find_stick(&mut ticket, &dir, &drives) {
            Ok(false) | Err(_) if tries_left > 0 && stick::is_in(&drives, &id) => thread::sleep(Duration::from_millis(300)),
            other => {
                other?;
                break;
            }
        }
    }
    if crate::session::workstation_locked() {
        return Err(AppError::msg("Unlock Windows first"));
    }
    let signature = hello::sign(&ticket)?;
    let (status, fresh) = {
        let mut vault = state.vault.lock();
        vault.finish_hello_unlock(&ticket, &signature)?;
        (vault.status(), vault.renew_stick(&ticket, &signature))
    };
    // The vault is open. If the stick is already gone or full, its old secret keeps working, and Settings says so.
    if let Ok(Some(fresh)) = fresh {
        if fresh.write().is_ok() && state.vault.lock().settle_stick(&fresh).is_ok() {
            fresh.remove_older();
        }
    }
    status
}

#[tauri::command(async)]
pub fn stick_turn_off(state: State<AppState>) -> AppResult<()> {
    let _only = STICK_IN_USE.lock();
    let dir = state.vault.lock().data_dir.clone();
    let id = hello::stick_id(&dir);
    state.vault.lock().turn_off_hello(Way::Stick)?;
    if let Some(id) = id {
        stick::forget(&stick::drives(), &id);
    }
    Ok(())
}

#[tauri::command]
pub fn lock_vault(state: State<AppState>) -> AppResult<()> {
    state.vault.lock().lock();
    Ok(())
}

#[tauri::command]
pub fn touch_activity(state: State<AppState>) -> AppResult<()> {
    state.vault.lock().touch();
    Ok(())
}

#[tauri::command]
pub fn stored_secret_key_available(state: State<AppState>) -> AppResult<bool> {
    Ok(state.vault.lock().stored_secret_key_available())
}

#[tauri::command]
pub fn list_items(
    state: State<AppState>,
    query: Option<String>,
    category: Option<String>,
    tag: Option<String>,
    favorites_only: Option<bool>,
) -> AppResult<Vec<ItemSummary>> {
    state.vault.lock().list_items(
        query.as_deref(),
        category.as_deref(),
        tag.as_deref(),
        favorites_only.unwrap_or(false),
    )
}

#[tauri::command]
pub fn list_tags(state: State<AppState>) -> AppResult<Vec<String>> {
    state.vault.lock().all_tags()
}

#[tauri::command]
pub fn get_item_detail(state: State<AppState>, id: String) -> AppResult<ItemDetailView> {
    state.vault.lock().get_item_detail(&id)
}

#[tauri::command]
pub fn get_item_for_edit(state: State<AppState>, id: String) -> AppResult<ItemEditView> {
    state.vault.lock().get_item_for_edit(&id)
}

#[tauri::command]
pub fn save_item_edit(
    state: State<AppState>,
    item: ItemEditView,
    secrets: ItemSecretPatch,
) -> AppResult<ItemDetailView> {
    let mut vault = state.vault.lock();
    let saved = vault.save_item_edit(item, secrets)?;
    vault.get_item_detail(&saved.id)
}

#[tauri::command]
pub fn reveal_secret(state: State<AppState>, id: String, field: String) -> AppResult<String> {
    state.vault.lock().reveal_secret(&id, &field)
}

#[tauri::command]
pub fn copy_secret_to_clipboard(state: State<AppState>, item_id: String, field: String) -> AppResult<()> {
    state.vault.lock().copy_secret_to_clipboard(&item_id, &field)
}

#[tauri::command]
pub fn delete_item(state: State<AppState>, id: String) -> AppResult<()> {
    state.vault.lock().delete_item(&id)
}

#[tauri::command]
pub fn list_trash(state: State<AppState>) -> AppResult<Vec<ItemSummary>> {
    state.vault.lock().list_trash()
}

#[tauri::command]
pub fn restore_item(state: State<AppState>, id: String) -> AppResult<()> {
    state.vault.lock().restore_item(&id)
}

#[tauri::command]
pub fn toggle_favorite(state: State<AppState>, id: String) -> AppResult<ItemDetailView> {
    state.vault.lock().toggle_favorite(&id)
}

#[tauri::command]
pub fn set_group(state: State<AppState>, ids: Vec<String>, group: String) -> AppResult<()> {
    state.vault.lock().set_group(&ids, &group)
}

#[tauri::command]
pub fn generate_secret(options: GeneratorOptions) -> AppResult<String> {
    generator::generate(&options)
}

#[tauri::command]
pub fn generate_diceware() -> AppResult<String> {
    generator::generate_diceware()
}

#[tauri::command]
pub fn password_strength(password: String) -> crate::password_strength::PasswordStrength {
    crate::password_strength::evaluate(&password)
}

#[tauri::command]
pub fn backup_health(state: State<AppState>) -> AppResult<BackupHealth> {
    Ok(state.vault.lock().backup_health())
}

#[tauri::command]
pub fn create_secondary_backup(state: State<AppState>) -> AppResult<BackupInfo> {
    state.vault.lock().create_secondary_backup()
}

#[tauri::command]
pub fn refresh_backups_after_password_change(state: State<AppState>) -> AppResult<BackupInfo> {
    state.vault.lock().refresh_backups_after_password_change()
}

#[tauri::command]
pub fn export_encrypted(state: State<AppState>, path: String) -> AppResult<ExportResult> {
    state.vault.lock().export_encrypted(PathBuf::from(path).as_path())
}

#[tauri::command]
pub fn export_plaintext_csv(state: State<AppState>, path: String, skip_damaged: Option<bool>) -> AppResult<ExportResult> {
    state
        .vault
        .lock()
        .export_plaintext_csv_with_skip(PathBuf::from(path).as_path(), skip_damaged.unwrap_or(false))
}

#[tauri::command]
pub fn totp_code(state: State<AppState>, id: String) -> AppResult<TotpCode> {
    state.vault.lock().totp_code(&id)
}

#[tauri::command]
pub fn copy_generated_secret(state: State<AppState>, value: String) -> AppResult<()> {
    let settings = state.vault.lock().settings().unwrap_or_default();
    crate::clipboard::copy_secret(&value, settings.clipboard_clear_seconds)
}

#[tauri::command]
pub fn preview_import(state: State<AppState>, path: String) -> AppResult<ImportPreview> {
    let text = Zeroizing::new(fs::read_to_string(&path).map_err(|e| AppError::msg(format!("Could not read CSV: {e}")))?);
    state.vault.lock().preview_import(&text, Some(PathBuf::from(path)))
}

#[tauri::command]
pub fn read_codes_file(state: State<AppState>, path: String) -> AppResult<crate::codes::CodesFile> {
    state.vault.lock().touch();
    crate::codes::read_file(&PathBuf::from(path))
}

#[tauri::command]
pub fn delete_codes_file(path: String) -> AppResult<()> {
    crate::codes::delete_file(&PathBuf::from(path))
}

#[tauri::command]
pub fn delete_import_csv(path: String) -> AppResult<()> {
    delete_plaintext_csv(PathBuf::from(path).as_path())
}

#[tauri::command]
pub fn change_master_password(
    state: State<AppState>,
    current_password: String,
    new_password: String,
    secret_key: Option<String>,
    rotate_vault_key: Option<bool>,
) -> AppResult<()> {
    let current_password = Zeroizing::new(current_password);
    let new_password = Zeroizing::new(new_password);
    let secret_key = secret_key.map(Zeroizing::new);
    state.vault.lock().change_master_password_and_rotate_key(
        &current_password,
        &new_password,
        secret_key.as_ref().map(|value| value.as_str()),
        rotate_vault_key.unwrap_or(false),
    )
}

#[tauri::command]
pub fn commit_import(state: State<AppState>, import_id: String, policy: DuplicatePolicy) -> AppResult<ImportCommitResult> {
    state.vault.lock().commit_import(&import_id, policy)
}

#[tauri::command]
pub fn watchtower_report(state: State<AppState>) -> AppResult<WatchtowerReport> {
    state.vault.lock().watchtower()
}

#[tauri::command]
pub fn get_settings(state: State<AppState>) -> AppResult<AppSettings> {
    state.vault.lock().settings()
}

#[tauri::command]
pub fn update_settings(app: AppHandle, state: State<AppState>, settings: AppSettings) -> AppResult<AppSettings> {
    let saved = state.vault.lock().update_settings(settings)?;
    register_shortcut(&app, &saved.quick_search_shortcut);
    Ok(saved)
}

#[tauri::command]
pub fn create_backup(state: State<AppState>, destination: Option<String>) -> AppResult<BackupInfo> {
    let dest = destination.map(PathBuf::from);
    state.vault.lock().create_backup(dest.as_deref())
}

#[tauri::command]
pub fn list_backups(state: State<AppState>) -> AppResult<Vec<BackupInfo>> {
    state.vault.lock().list_backups()
}

#[tauri::command]
pub fn restore_from_backup(
    state: State<AppState>,
    path: String,
    master_password: String,
    secret_key: String,
) -> AppResult<VaultStatus> {
    let master_password = Zeroizing::new(master_password);
    let secret_key = Zeroizing::new(secret_key);
    let mut vault = state.vault.lock();
    let safety = vault.restore_from_backup(PathBuf::from(path).as_path(), &master_password, &secret_key)?;
    let mut status = vault.status()?;
    status.restore_safety_copy = safety.map(|path| path.display().to_string());
    Ok(status)
}

#[tauri::command]
pub fn save_emergency_kit(
    state: State<AppState>,
    path: String,
    secret_key: Option<String>,
    master_password: Option<String>,
) -> AppResult<EmergencyKitSaveResult> {
    let secret_key = secret_key.map(Zeroizing::new);
    let master_password = master_password.map(Zeroizing::new);
    state.vault.lock().save_emergency_kit(
        PathBuf::from(path).as_path(),
        secret_key.as_ref().map(|value| value.as_str()),
        master_password.as_ref().map(|value| value.as_str()),
    )
}

#[tauri::command]
pub fn view_emergency_kit(state: State<AppState>, master_password: String) -> AppResult<EmergencyKitView> {
    let master_password = Zeroizing::new(master_password);
    state.vault.lock().view_emergency_kit(&master_password)
}

#[tauri::command]
pub fn emergency_kit_cloud_warning(state: State<AppState>, path: String) -> AppResult<Option<String>> {
    Ok(state.vault.lock().emergency_kit_cloud_warning(PathBuf::from(path).as_path()))
}

#[tauri::command]
pub fn delete_emergency_kit(state: State<AppState>) -> AppResult<()> {
    state.vault.lock().delete_emergency_kit_files()
}

#[tauri::command]
pub fn seed_demo_items(state: State<AppState>) -> AppResult<usize> {
    let mut vault = state.vault.lock();
    if !vault.list_items(None, None, None, false)?.is_empty() {
        return Ok(0);
    }
    let items = demo_items();
    let count = items.len();
    for item in items {
        vault.save_item(item)?;
    }
    Ok(count)
}

#[tauri::command]
pub fn preview_sample_import(state: State<AppState>) -> AppResult<ImportPreview> {
    let text = include_str!("../demo/sample-import.csv");
    state.vault.lock().preview_import(text, None)
}

// Off the main thread: a drive that does not answer must not freeze the window.
#[tauri::command(async)]
pub fn list_folder(path: Option<String>, extensions: Vec<String>) -> AppResult<crate::files::FolderView> {
    crate::files::list_folder(path.as_deref(), &extensions)
}

#[tauri::command(async)]
pub fn path_kind(path: String) -> &'static str {
    crate::files::path_kind(std::path::Path::new(&path))
}

#[tauri::command]
pub fn chrome_status(browser: State<Arc<Browser>>) -> AppResult<ChromeStatus> {
    browser.status()
}

/// Returns the code to type into the extension.
#[tauri::command]
pub fn connect_chrome(state: State<AppState>, browser: State<Arc<Browser>>) -> AppResult<String> {
    let code = browser.start_pairing()?;
    let data_dir = state.vault.lock().data_dir.clone();
    crate::browser::register(&data_dir)?;
    Ok(code)
}

#[tauri::command]
pub fn disconnect_chrome(browser: State<Arc<Browser>>) -> AppResult<()> {
    browser.disconnect()?;
    crate::browser::unregister()
}

/// The person's choices about the assistant.
#[derive(serde::Serialize)]
pub struct AssistantSettings {
    login: bool,
    signup: bool,
    card: bool,
    in_chat: bool,
    away_until: i64,
    connected: bool,
    program: String,
}

#[tauri::command]
pub fn assistant_settings(state: State<AppState>) -> AppResult<AssistantSettings> {
    let vault = state.vault.lock();
    Ok(AssistantSettings {
        login: Kind::Login.allowed(&vault)?,
        signup: Kind::Signup.allowed(&vault)?,
        card: Kind::Card.allowed(&vault)?,
        in_chat: crate::assistant::answers_in_chat(&vault)?,
        away_until: vault.away_until(),
        connected: vault.chrome_token()?.is_some(),
        program: std::env::current_exe()?.display().to_string(),
    })
}

/// Turns one kind of request on or off.
#[tauri::command]
pub fn set_assistant(state: State<AppState>, kind: String, on: bool) -> AppResult<()> {
    let kind = Kind::parse(&kind).ok_or_else(|| AppError::msg("Unknown switch"))?;
    state.vault.lock().set_value(&format!("assistant_{}", kind.name()), on.then_some("1"))
}

#[tauri::command]
pub fn set_assistant_where(state: State<AppState>, in_chat: bool) -> AppResult<()> {
    let mut vault = state.vault.lock();
    if !in_chat {
        vault.set_away(0)?; // nobody can answer in a locked window
    }
    vault.set_value("assistant_where", Some(if in_chat { "chat" } else { "strongbox" }))
}

#[tauri::command]
pub fn set_away(state: State<AppState>, hours: u32) -> AppResult<()> {
    state.vault.lock().set_away(hours)
}

#[tauri::command]
pub fn assistant_activity(state: State<AppState>) -> AppResult<Vec<Activity>> {
    state.vault.lock().activity()
}

/// What the assistant is asking right now, if anything.
#[tauri::command]
pub fn assistant_request(state: State<AppState>, browser: State<Arc<Browser>>) -> AppResult<Option<crate::assistant::Request>> {
    browser.desk.request(&state.vault.lock())
}

/// The person's answer. No item and no name means no.
#[tauri::command]
pub fn assistant_answer(state: State<AppState>, browser: State<Arc<Browser>>, id: u64, item: Option<String>, username: Option<String>) -> AppResult<()> {
    browser.desk.answer(&mut state.vault.lock(), id, item.as_deref(), username.as_deref())
}

#[tauri::command]
pub fn quit_app(app: AppHandle, state: State<AppState>) {
    crate::vault::prepare_for_exit(&state.vault);
    app.exit(0);
}

#[tauri::command]
pub fn open_emergency_kit(state: State<AppState>, master_password: Option<String>) -> AppResult<String> {
    let vault = state.vault.lock();
    if let Some(password) = master_password.as_deref().filter(|value| !value.is_empty()) {
        vault.verify_master_password(password)?;
    }
    let pdf = vault.emergency_kit_path();
    if pdf.as_os_str().is_empty() || !pdf.exists() {
        return Err(AppError::msg("Save or print the Emergency Kit first. Ahiram does not leave a kit on disk unless you ask."));
    }
    #[cfg(windows)]
    {
        // Straight to Windows, not through a command line, where some signs in a folder name mean something else.
        use windows::core::{w, HSTRING, PCWSTR};
        use windows::Win32::UI::{Shell::ShellExecuteW, WindowsAndMessaging::SW_SHOWNORMAL};
        let opened = unsafe { ShellExecuteW(None, w!("open"), &HSTRING::from(pdf.as_path()), PCWSTR::null(), PCWSTR::null(), SW_SHOWNORMAL) };
        if opened.0 as usize <= 32 {
            return Err(AppError::msg("Could not open the Emergency Kit."));
        }
    }
    Ok(pdf.display().to_string())
}

fn demo_items() -> Vec<VaultItem> {
    let now = crate::vault::now_secs();
    vec![
        demo_login("GitHub", "octocat", "Tr0ub4dor&3-demo", "https://github.com/login", "otpauth://totp/GitHub:octocat?secret=JBSWY3DPEHPK3PXP&issuer=GitHub", true, vec!["work"], now),
        demo_login("Fastmail", "ada.lovelace@fastmail.com", "correct-horse-battery-staple", "https://www.fastmail.com", "", true, vec!["personal"], now),
        demo_login("Northshore Bank", "ada.l", "password", "https://bank.northshore.example", "", false, vec!["finance"], now),
        demo_login("Office Wi-Fi", "northshore", "short", "https://router.local", "", false, vec!["home"], now),
        demo_login("Shared Lab", "lab-user", "password", "https://lab.example", "", false, vec!["work"], now),
        VaultItem {
            id: String::new(),
            category: Category::Card,
            favorite: false,
            created_at: now,
            updated_at: now,
            unreadable: false,
            payload: ItemPayload {
                title: "Visa Everyday".into(),
                cardholder: "Ada Lovelace".into(),
                card_number: "4111111111111111".into(),
                card_expiry: "09/29".into(),
                card_cvv: "123".into(),
                tags: vec!["finance".into()],
                ..Default::default()
            },
        },
        VaultItem {
            id: String::new(),
            category: Category::ApiKey,
            favorite: false,
            created_at: now,
            updated_at: now,
            unreadable: false,
            payload: ItemPayload {
                title: "AWS Production".into(),
                username: "ada-admin".into(),
                api_key: "AKIADEMOKEYEXAMPLE".into(),
                api_secret: "demoSecretValueDoNotUse".into(),
                tags: vec!["work".into()],
                ..Default::default()
            },
        },
        VaultItem {
            id: String::new(),
            category: Category::Note,
            favorite: false,
            created_at: now,
            updated_at: now,
            unreadable: false,
            payload: ItemPayload {
                title: "Recovery codes".into(),
                notes: "Store printed recovery codes with the Emergency Kit, not in email.".into(),
                tags: vec!["personal".into()],
                ..Default::default()
            },
        },
    ]
}

fn demo_login(
    title: &str,
    username: &str,
    password: &str,
    url: &str,
    totp: &str,
    favorite: bool,
    tags: Vec<&str>,
    now: i64,
) -> VaultItem {
    VaultItem {
        id: String::new(),
        category: Category::Login,
        favorite,
        created_at: now,
        updated_at: now,
        unreadable: false,
        payload: ItemPayload {
            title: title.into(),
            username: username.into(),
            password: password.into(),
            url: url.into(),
            totp: totp.into(),
            tags: tags.into_iter().map(|t| t.to_string()).collect(),
            ..Default::default()
        },
    }
}

pub fn spawn_autolock(app: AppHandle, vault: Arc<SharedVault>) {
    thread::spawn(move || {
        let mut prev_tick = crate::session::now_tick_ms();
        let mut prev_wall = crate::session::now_wall_ms();
        loop {
            thread::sleep(Duration::from_secs(5));
            let tick = crate::session::now_tick_ms();
            let wall = crate::session::now_wall_ms();
            let slept = crate::session::sleep_gap_detected(prev_tick, prev_wall, tick, wall);
            prev_tick = tick;
            prev_wall = wall;
            let locked_desktop = crate::session::workstation_locked();
            let mut guard = vault.lock();
            let open = guard.status().map(|s| !s.locked).unwrap_or(false);
            let locked = if slept {
                // Sleep always locks fully, also when the person said they are away.
                guard.lock();
                open
            } else if locked_desktop && open {
                guard.rest();
                true
            } else {
                guard.maybe_autolock()
            };
            if let Err(err) = guard.run_daily_backup_if_needed() {
                let _ = crate::backup::write_last_backup_error(&guard.data_dir, &err.to_string());
            }
            drop(guard);
            if locked {
                let _ = app.emit("vault-locked", ());
            }
        }
    });
}

/// Locks as soon as the stick that opened the vault is pulled out, and tells the unlock page when it is plugged in.
pub fn spawn_stick_watch(app: AppHandle, vault: Arc<SharedVault>) {
    thread::spawn(move || {
        let mut plugs = PlugIns::default();
        let mut next_look = Instant::now();
        let (mut awake, mut wall) = (crate::session::now_tick_ms(), crate::session::now_wall_ms());
        loop {
            thread::sleep(Duration::from_millis(300));
            let (awake_now, wall_now) = (crate::session::now_tick_ms(), crate::session::now_wall_ms());
            // Waking up looks as if every stick was just plugged in. Windows can also need seconds to answer about a new stick,
            // but the PC is awake then.
            let slept = wall_now.saturating_sub(wall) > awake_now.saturating_sub(awake) + 3_000;
            (awake, wall) = (awake_now, wall_now);
            if slept || crate::session::workstation_locked() {
                plugs.ignore_for_now();
            }

            let opened_with = vault.lock().opened_with();
            if let Some((locks, stick)) = opened_with {
                // It may have been opened before the plug-in was noticed. After a lock that would look new.
                plugs.forget();
                // Asked twice, so that one hiccup of a stick doesn't lock.
                if stick.is_still_there() {
                    continue;
                }
                thread::sleep(Duration::from_millis(100));
                if !stick.is_still_there() && vault.lock().lock_without_stick(locks) {
                    let _ = app.emit("vault-locked", ());
                    plugs.seen(false);
                }
                continue;
            }

            if Instant::now() < next_look {
                continue;
            }
            next_look = Instant::now() + Duration::from_millis(900);
            let (locked, dir) = {
                let vault = vault.lock();
                (vault.is_locked(), vault.data_dir.clone())
            };
            let id = if locked { hello::stick_id(&dir) } else { None };
            let Some(id) = id else {
                plugs.forget();
                continue;
            };
            let new = plugs.seen(stick::is_in(&stick::drives(), &id));
            if new {
                show_main_window(&app); // so that it never opens out of sight
                let _ = app.emit("stick-plugged-in", ());
            }
        }
    });
}

/// Tells a stick that was just plugged in from one that was in all along.
#[derive(Default)]
struct PlugIns {
    was_in: Option<bool>,
    quiet_until: Option<Instant>,
}

impl PlugIns {
    fn seen(&mut self, is_in: bool) -> bool {
        let new = is_in && self.was_in == Some(false) && self.quiet_until.map_or(true, |until| Instant::now() >= until);
        self.was_in = Some(is_in);
        new
    }

    fn forget(&mut self) {
        self.was_in = None;
    }

    /// Windows needs a moment to find the sticks again.
    fn ignore_for_now(&mut self) {
        self.quiet_until = Some(Instant::now() + Duration::from_secs(10));
    }
}

#[cfg(test)]
mod tests {
    use super::PlugIns;

    #[test]
    fn only_a_stick_that_was_out_before_counts_as_plugged_in() {
        let mut plugs = PlugIns::default();
        assert!(!plugs.seen(true), "in when the page opened");
        assert!(!plugs.seen(true) && !plugs.seen(false));
        assert!(plugs.seen(true) && !plugs.seen(true));
        plugs.seen(false);
        plugs.forget();
        assert!(!plugs.seen(true), "the vault was open in between");
        plugs.seen(false);
        plugs.forget();
        assert!(!plugs.seen(true), "opened with the button before the plug-in was noticed, then locked");
        plugs.seen(false);
        plugs.ignore_for_now();
        assert!(!plugs.seen(true), "the PC just woke up");
    }
}

pub trait FocusableWindow {
    fn unminimize_window(&self);
    fn show_window(&self);
    fn focus_window(&self);
}

impl FocusableWindow for tauri::WebviewWindow {
    fn unminimize_window(&self) {
        let _ = self.unminimize();
    }
    fn show_window(&self) {
        let _ = self.show();
    }
    fn focus_window(&self) {
        let _ = self.set_focus();
    }
}

/// Restore, show, and focus the already-running Ahiram window.
pub fn focus_existing_instance(window: Option<&dyn FocusableWindow>) {
    if let Some(window) = window {
        window.unminimize_window();
        window.show_window();
        window.focus_window();
    }
}

pub fn show_main_window(app: &AppHandle) {
    if let Some(window) = app.get_webview_window("main") {
        focus_existing_instance(Some(&window));
    }
}

pub fn handle_second_instance(app: &AppHandle) {
    show_main_window(app);
}

pub fn register_shortcut(app: &AppHandle, shortcut: &str) {
    let normalized = shortcut.trim().to_lowercase().replace(' ', "");
    let _ = app.global_shortcut().unregister_all();
    if let Err(err) = app.global_shortcut().register(normalized.as_str()) {
        eprintln!("Could not register quick-search shortcut: {err}");
        let _ = app.global_shortcut().register("ctrl+shift+space");
    }
}

pub fn protect_window_from_capture(app: &AppHandle) {
    #[cfg(windows)]
    {
        // Demo screenshots need a capturable window. Release builds ignore this switch.
        #[cfg(debug_assertions)]
        if std::env::var("AHIRAM_ALLOW_CAPTURE").ok().as_deref() == Some("1") {
            return;
        }
        if let Some(window) = app.get_webview_window("main") {
            if let Ok(hwnd) = window.hwnd() {
                unsafe {
                    let affinity = if crate::osinfo::windows_build() >= 19041 {
                        windows::Win32::UI::WindowsAndMessaging::WDA_EXCLUDEFROMCAPTURE
                    } else {
                        windows::Win32::UI::WindowsAndMessaging::WDA_MONITOR
                    };
                    let result = windows::Win32::UI::WindowsAndMessaging::SetWindowDisplayAffinity(
                        windows::Win32::Foundation::HWND(hwnd.0 as _),
                        affinity,
                    );
                    crate::osinfo::set_capture_exclusion_active(result.is_ok() && crate::osinfo::windows_build() >= 19041);
                }
            }
        }
    }
    #[cfg(not(windows))]
    {
        let _ = app;
    }
}

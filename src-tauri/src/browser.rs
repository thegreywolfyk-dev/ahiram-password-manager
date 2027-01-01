//! The private link to the Ahiram extension in Chrome. Nothing here listens on the network.
//!
//! Chrome starts a second copy of this program (`run_host`), which only passes messages to the running
//! app over a pipe that this Windows user alone can open. The app decides what to answer.
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use parking_lot::Mutex;
use rand::{rngs::OsRng, Rng, RngCore};
use serde::Serialize;
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use zeroize::Zeroize;

use crate::assistant::Desk;
use crate::error::{AppError, AppResult};
use crate::generator;
use crate::models::{Category, GeneratorOptions, ItemPayload, VaultItem};
use crate::sites;
use crate::vault::{SharedVault, VaultService};

/// The Ahiram extensions that may start this program. Nothing else may.
const EXTENSIONS: &[&str] = &[
    // Loaded from the program folder. Fixed by the "key" in extension/manifest.json.
    "chrome-extension://jaegpnmpjlpcpncpabbpbfiehpjphddh/",
    // The Chrome Web Store gives its copy an address of its own. It goes here once the store has made it.
];
/// A trial build must never take over the real app's place in Chrome.
#[cfg(debug_assertions)]
const HOST_NAME: &str = "com.strongbox.trial";
#[cfg(not(debug_assertions))]
const HOST_NAME: &str = "com.strongbox.app";
const MAX_MESSAGE: usize = 1024 * 1024;
const CODE_LETTERS: &[u8] = b"23456789ABCDEFGHJKLMNPQRSTVWXYZ";
const CODE_LIFE: Duration = Duration::from_secs(10 * 60);
const CODE_TRIES: u8 = 5;
/// Nobody signs in to this many different accounts in an hour, but a program that empties the vault would.
const MANY: usize = 30;
const MANY_IN: Duration = Duration::from_secs(60 * 60);

struct Pairing {
    code: String,
    until: Instant,
    tries_left: u8,
}

#[derive(Serialize)]
pub struct ChromeStatus {
    pub connected: bool,
    /// A code is showing that nobody has used yet.
    pub waiting: bool,
    pub folder: String,
}

/// What the rest of the app should do.
pub enum Tell {
    /// Show the window.
    Window,
    /// Show the window: a request from the assistant waits in it.
    Asks,
    /// Say on the screen that an AI assistant used Ahiram.
    Notice(String),
}

pub struct Browser {
    vault: Arc<SharedVault>,
    pairing: Mutex<Option<Pairing>>,
    tell: Box<dyn Fn(Tell) + Send + Sync>,
    given: Mutex<Given>,
    pub desk: Desk,
}

/// Which logins and cards Chrome got lately, to notice when something takes them all.
#[derive(Default)]
struct Given {
    items: Vec<(String, Instant)>,
    /// The vault's lock count when Chrome was stopped. Unlocking again with the Master Password ends that.
    stopped: Option<u64>,
}

impl Given {
    /// Whether this one may still go out, and whether the person should be told that it stopped just now.
    fn allow(&mut self, id: &str, locks: u64) -> (bool, bool) {
        if self.stopped.is_some_and(|at| at != locks) {
            *self = Given::default();
        }
        if self.stopped.is_some() {
            return (false, false);
        }
        self.items.retain(|(_, at)| at.elapsed() < MANY_IN);
        if !self.items.iter().any(|(item, _)| item == id) {
            if self.items.len() >= MANY {
                self.stopped = Some(locks);
                return (false, true);
            }
            self.items.push((id.into(), Instant::now()));
        }
        (true, false)
    }
}

fn hash(token: &str) -> String {
    hex::encode(Sha256::digest(token.as_bytes()))
}

pub(crate) fn text<'a>(message: &'a Value, key: &str) -> &'a str {
    message[key].as_str().unwrap_or("")
}

/// The logins of one site, best fit first.
pub(crate) fn logins(vault: &VaultService, url: &str) -> AppResult<Vec<VaultItem>> {
    let mut found = Vec::new();
    for item in vault.list_items(None, Some("login"), None, false)? {
        if item.unreadable {
            continue;
        }
        if let Some(fit) = sites::fit(&item.url, url) {
            found.push((fit, vault.get_item(&item.id)?));
        }
    }
    found.sort_by_key(|(fit, _)| *fit);
    Ok(found.into_iter().map(|(_, item)| item).collect())
}

fn names(items: &[VaultItem]) -> Value {
    items.iter().map(|i| json!({ "id": i.id, "title": i.payload.title, "username": i.payload.username })).collect()
}

impl Browser {
    pub fn new(vault: Arc<SharedVault>, tell: impl Fn(Tell) + Send + Sync + 'static) -> Self {
        Self { vault, pairing: Mutex::new(None), tell: Box::new(tell), given: Mutex::default(), desk: Desk::default() }
    }

    pub fn status(&self) -> AppResult<ChromeStatus> {
        let folder = std::env::current_exe()?.with_file_name("extension");
        let connected = self.vault.lock().chrome_token()?.is_some();
        let waiting = self.pairing.lock().as_ref().is_some_and(|p| p.until > Instant::now());
        Ok(ChromeStatus { connected, waiting, folder: folder.display().to_string() })
    }

    /// Starts waiting for the extension. The person copies the code from this window into Chrome, so a
    /// program that can't see the window can't connect.
    pub fn start_pairing(&self) -> AppResult<String> {
        self.vault.lock().chrome_token()?; // must be unlocked
        let letters: String = (0..8).map(|_| CODE_LETTERS[OsRng.gen_range(0..CODE_LETTERS.len())] as char).collect();
        *self.pairing.lock() = Some(Pairing { code: letters.clone(), until: Instant::now() + CODE_LIFE, tries_left: CODE_TRIES });
        Ok(format!("{}-{}", &letters[..4], &letters[4..]))
    }

    pub fn disconnect(&self) -> AppResult<()> {
        *self.pairing.lock() = None;
        self.vault.lock().set_chrome_token(None)
    }

    fn pair(&self, vault: &mut VaultService, code: &str) -> AppResult<Value> {
        let code: String = code.chars().filter(char::is_ascii_alphanumeric).collect::<String>().to_ascii_uppercase();
        let mut slot = self.pairing.lock();
        let Some(pairing) = slot.as_mut().filter(|p| p.until > Instant::now()) else {
            *slot = None;
            return Err(AppError::msg("In Ahiram, open Settings and press Connect Chrome to get a code."));
        };
        if pairing.code != code {
            pairing.tries_left -= 1;
            if pairing.tries_left == 0 {
                *slot = None;
                return Err(AppError::msg("Too many wrong codes. Press Connect Chrome again for a new one."));
            }
            return Err(AppError::msg("That code isn't right."));
        }
        let mut bytes = [0u8; 32];
        OsRng.fill_bytes(&mut bytes);
        let token = hex::encode(bytes);
        vault.set_chrome_token(Some(&hash(&token)))?;
        *slot = None;
        Ok(json!({ "token": token }))
    }

    fn answer(&self, message: &Value) -> AppResult<Value> {
        let command = text(message, "cmd");
        if command == "show" {
            (self.tell)(Tell::Window);
            return Ok(json!({}));
        }
        if matches!(command, "assistant" | "job") {
            // These also work while the person is away and the window is locked.
            let (reply, tell) = self.vault.lock().for_assistant(|vault| {
                let known = vault.chrome_token()?;
                if command == "assistant" {
                    // Another copy of this program may only ask. See assistant.rs for who may answer.
                    self.desk.from_assistant(vault, message)
                } else if known.as_deref() != Some(hash(text(message, "token")).as_str()) {
                    Ok((json!({ "error": "not_paired" }), None))
                } else {
                    self.desk.page(vault, message)
                }
            })?;
            if let Some(tell) = tell {
                (self.tell)(tell);
            }
            return Ok(reply);
        }
        let mut vault = self.vault.lock();
        // Fails here while the vault is locked.
        let known = vault.chrome_token()?;
        if command == "pair" {
            return self.pair(&mut vault, text(message, "code"));
        }
        if known.as_deref() != Some(hash(text(message, "token")).as_str()) {
            return Ok(json!({ "error": "not_paired" }));
        }
        let url = text(message, "url");
        if matches!(command, "fill" | "fill_card") {
            // Checked first, so that only real ones count.
            let id = vault.get_item(text(message, "item"))?.id;
            let (allowed, just_stopped) = self.given.lock().allow(&id, vault.locks);
            if !allowed {
                drop(vault);
                if just_stopped {
                    (self.tell)(Tell::Notice("Chrome asked for very many logins, so Ahiram stopped giving them.".into()));
                }
                return Err(AppError::msg("Chrome asked for very many logins, so Ahiram stopped. Lock Ahiram and unlock it to go on."));
            }
        }
        match command {
            "status" => Ok(json!({})),
            "list" => Ok(json!({ "items": names(&logins(&vault, url)?) })),
            "generate" => {
                vault.touch(); // stay open long enough to save it
                Ok(json!({ "password": generator::generate(&GeneratorOptions::default())? }))
            }
            "fill" => {
                // The site is checked again here, so the extension can't be talked into giving a login to another site.
                let item = own_login(&vault, text(message, "item"), url)?;
                vault.touch();
                Ok(json!({ "username": item.payload.username, "password": item.payload.password.as_str() }))
            }
            // Cards aren't tied to a site, so the list says only which card, and the person picks.
            // Notes and API keys have no command here at all.
            "cards" => {
                let mut cards = Vec::new();
                for item in vault.list_items(None, Some("card"), None, false)?.iter().filter(|i| !i.unreadable) {
                    cards.push(json!({ "id": item.id, "title": item.title, "ends": vault.card_ends(&item.id)? }));
                }
                Ok(json!({ "items": cards }))
            }
            "fill_card" => {
                let details = card_details(&vault, text(message, "item"), url)?;
                vault.touch();
                Ok(details)
            }
            "check" => check(&vault, url, text(message, "username").trim(), text(message, "password")),
            "save" => {
                save(&mut vault, url, text(message, "username").trim(), text(message, "password"), text(message, "item"))?;
                Ok(json!({ "saved": true }))
            }
            _ => Err(AppError::msg("Unknown request")),
        }
    }

    /// One message in, one message out. Never panics on bad input.
    pub fn handle(&self, bytes: &[u8]) -> Vec<u8> {
        let message: Value = serde_json::from_slice(bytes).unwrap_or_default();
        let mut reply = match self.answer(&message) {
            Ok(reply) => reply,
            Err(AppError::Locked) => json!({ "error": "locked" }),
            Err(err) => json!({ "error": err.to_string() }),
        };
        reply["id"] = message["id"].clone();
        serde_json::to_vec(&reply).unwrap_or_default()
    }
}

pub(crate) fn own_login(vault: &VaultService, id: &str, url: &str) -> AppResult<VaultItem> {
    let item = vault.get_item(id)?;
    if item.category != Category::Login || sites::fit(&item.payload.url, url).is_none() {
        return Err(AppError::msg("That login belongs to another site."));
    }
    Ok(item)
}

pub(crate) fn card_details(vault: &VaultService, id: &str, url: &str) -> AppResult<Value> {
    let item = vault.get_item(id)?;
    if item.category != Category::Card || sites::name(url).is_none() {
        return Err(AppError::msg("Cards are filled on secure pages only."));
    }
    let card = &item.payload;
    Ok(json!({ "number": card.card_number.as_str(), "name": card.cardholder, "expiry": card.card_expiry, "code": card.card_cvv.as_str() }))
}

/// Is a typed login new, changed, or already saved? Never says what the saved password is.
fn check(vault: &VaultService, url: &str, username: &str, password: &str) -> AppResult<Value> {
    let saved = logins(vault, url)?;
    if username.is_empty() {
        // A change-password page often doesn't show whose it is, so ask instead of guessing.
        return Ok(if saved.iter().any(|i| i.payload.password == password) {
            json!({ "kind": "same" })
        } else if saved.is_empty() {
            json!({ "kind": "new" })
        } else {
            json!({ "kind": "choose", "items": names(&saved) })
        });
    }
    Ok(match saved.iter().find(|i| i.payload.username.trim().eq_ignore_ascii_case(username)) {
        Some(item) if item.payload.password == password => json!({ "kind": "same" }),
        Some(item) => json!({ "kind": "update", "item": item.id }),
        None => json!({ "kind": "new" }),
    })
}

pub(crate) fn save(vault: &mut VaultService, url: &str, username: &str, password: &str, id: &str) -> AppResult<()> {
    if password.is_empty() || password.len() > 1024 || username.len() > 512 {
        return Err(AppError::msg("That login can't be saved."));
    }
    let title = sites::name(url).ok_or_else(|| AppError::msg("Logins are saved from secure pages only."))?;
    let mut item = if id.is_empty() {
        VaultItem {
            id: String::new(),
            category: Category::Login,
            favorite: false,
            created_at: 0,
            updated_at: 0,
            unreadable: false,
            payload: ItemPayload { title, url: url.into(), username: username.into(), ..Default::default() },
        }
    } else {
        own_login(vault, id, url)?
    };
    let saved = item.payload.username.trim();
    if !username.is_empty() && !saved.is_empty() && !saved.eq_ignore_ascii_case(username) {
        return Err(AppError::msg("That password belongs to another username, so nothing was changed."));
    }
    if saved.is_empty() {
        item.payload.username = username.into();
    }
    item.payload.password = password.into();
    vault.save_item(item)?; // keeps the old password as the previous one
    Ok(())
}

fn read_message(from: &mut impl Read) -> io::Result<Vec<u8>> {
    let mut size = [0u8; 4];
    from.read_exact(&mut size)?;
    let size = u32::from_le_bytes(size) as usize;
    if size > MAX_MESSAGE {
        return Err(io::ErrorKind::InvalidData.into());
    }
    let mut bytes = vec![0; size];
    from.read_exact(&mut bytes)?;
    Ok(bytes)
}

fn write_message(to: &mut impl Write, bytes: &[u8]) -> io::Result<()> {
    to.write_all(&(bytes.len() as u32).to_le_bytes())?;
    to.write_all(bytes)?;
    to.flush()
}

/// One pipe per Windows user, and another for a trial vault.
fn pipe_name() -> String {
    #[allow(unused_mut)]
    let mut place = dirs::data_local_dir().unwrap_or_default();
    #[cfg(debug_assertions)]
    if let Ok(custom) = std::env::var("AHIRAM_DATA_DIR") {
        place = PathBuf::from(custom);
    }
    format!(r"\\.\pipe\ahiram-{}", &hash(&place.to_string_lossy().to_lowercase())[..16])
}

/// True when Chrome started this copy to pass messages.
pub fn started_by_chrome() -> bool {
    std::env::args().any(|arg| EXTENSIONS.contains(&arg.as_str()))
}

/// One question to the running app, from another copy of this program.
pub(crate) fn ask_app(message: &Value) -> io::Result<Value> {
    let reply = windows_link::ask(&pipe_name(), &serde_json::to_vec(message)?)?;
    Ok(serde_json::from_slice(&reply)?)
}

pub(crate) use windows_link::start_app;

/// True while the small copy with this number is running. Tests have no number.
pub(crate) fn still_runs(client: u64) -> bool {
    client == 0 || u32::try_from(client).is_ok_and(windows_link::is_us)
}

/// Passes messages between Chrome and the running app until Chrome closes the link.
pub fn run_host() {
    let (mut from, mut to) = (io::stdin().lock(), io::stdout().lock());
    let pipe = pipe_name();
    while let Ok(mut message) = read_message(&mut from) {
        let mut reply = windows_link::ask(&pipe, &message).unwrap_or_else(|_| {
            let asked: Value = serde_json::from_slice(&message).unwrap_or_default();
            let started = text(&asked, "cmd") == "show"
                && windows_link::start_app().is_ok();
            let reply = if started { json!({ "id": asked["id"] }) } else { json!({ "id": asked["id"], "error": "not_running" }) };
            serde_json::to_vec(&reply).unwrap_or_default()
        });
        let sent = write_message(&mut to, &reply);
        message.zeroize();
        reply.zeroize();
        if sent.is_err() {
            break;
        }
    }
}

/// Answers the extension for as long as the app runs.
pub fn start(browser: Arc<Browser>) {
    std::thread::spawn(move || {
        // Only fails while an older copy is still closing, so try again.
        while let Err(err) = windows_link::serve(&pipe_name(), |bytes| browser.handle(bytes)) {
            eprintln!("The Chrome link could not start yet: {err}");
            std::thread::sleep(Duration::from_secs(1));
        }
    });
}

/// Tells Chrome where this program is, and that only the Ahiram extension may start it.
pub fn register(data_dir: &std::path::Path) -> AppResult<()> {
    let file = write_link_file(data_dir)?;
    windows_link::set_registered(HOST_NAME, Some(&file.display().to_string()))
}

/// After an update moved or renamed the program, or knows another extension, an existing Chrome link is out of date. Put it right.
pub fn refresh_link(data_dir: &std::path::Path) -> AppResult<()> {
    let Ok(old) = std::fs::read(data_dir.join("chrome-link.json")) else { return Ok(()) };
    let old: serde_json::Value = serde_json::from_slice(&old).unwrap_or_default();
    if old != link_manifest()? {
        write_link_file(data_dir)?;
    }
    Ok(())
}

fn link_manifest() -> AppResult<Value> {
    Ok(json!({ "name": HOST_NAME, "description": "Ahiram", "path": std::env::current_exe()?, "type": "stdio", "allowed_origins": EXTENSIONS }))
}

fn write_link_file(data_dir: &std::path::Path) -> AppResult<std::path::PathBuf> {
    // Not beside the program, so the program's own folder never needs to be writable.
    let file = data_dir.join("chrome-link.json");
    std::fs::write(&file, serde_json::to_vec_pretty(&link_manifest()?)?)?;
    Ok(file)
}

pub fn unregister() -> AppResult<()> {
    windows_link::set_registered(HOST_NAME, None)
}

mod windows_link {
    use std::fs::{File, OpenOptions};
    use std::io;
    use std::mem::ManuallyDrop;
    use std::os::windows::fs::OpenOptionsExt;
    use std::os::windows::io::{AsRawHandle, FromRawHandle};
    use std::os::windows::process::CommandExt;
    use std::process::{Command, Stdio};
    use std::time::{Duration, Instant};

    use windows::core::{w, HSTRING, PWSTR};
    use windows::Win32::Foundation::{CloseHandle, LocalFree, ERROR_FILE_NOT_FOUND, ERROR_PIPE_CONNECTED, HANDLE, HLOCAL, INVALID_HANDLE_VALUE};
    use windows::Win32::Security::Authorization::{ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1};
    use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
    use windows::Win32::Storage::FileSystem::{FlushFileBuffers, FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX};
    use windows::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, GetNamedPipeClientProcessId, GetNamedPipeServerProcessId,
        PIPE_READMODE_BYTE, PIPE_REJECT_REMOTE_CLIENTS, PIPE_TYPE_BYTE, PIPE_WAIT,
    };
    use windows::Win32::System::Registry::{RegDeleteTreeW, RegSetKeyValueW, HKEY_CURRENT_USER, REG_SZ};
    use windows::Win32::System::Threading::{OpenProcess, QueryFullProcessImageNameW, PROCESS_NAME_WIN32, PROCESS_QUERY_LIMITED_INFORMATION};

    use super::{read_message, write_message};
    use crate::error::{AppError, AppResult};

    fn program(pid: u32) -> Option<String> {
        unsafe {
            let process = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, pid).ok()?;
            let mut buffer = [0u16; 1024];
            let mut size = buffer.len() as u32;
            let found = QueryFullProcessImageNameW(process, PROCESS_NAME_WIN32, PWSTR(buffer.as_mut_ptr()), &mut size);
            let _ = CloseHandle(process);
            found.ok()?;
            Some(String::from_utf16_lossy(&buffer[..size as usize]).to_lowercase())
        }
    }

    /// Both ends must be this very program, so another program can't pose as either one.
    pub fn is_us(pid: u32) -> bool {
        let us = program(std::process::id());
        us.is_some() && program(pid) == us
    }

    pub fn serve(name: &str, answer: impl Fn(&[u8]) -> Vec<u8>) -> AppResult<()> {
        let failed = |err: windows::core::Error| AppError::msg(err.to_string());
        unsafe {
            // Only the Windows user who started the app may open the pipe, and never from another PC.
            let mut owner_only = PSECURITY_DESCRIPTOR::default();
            ConvertStringSecurityDescriptorToSecurityDescriptorW(w!("D:P(A;;GA;;;OW)"), SDDL_REVISION_1, &mut owner_only, None).map_err(failed)?;
            let security = SECURITY_ATTRIBUTES {
                nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
                lpSecurityDescriptor: owner_only.0,
                bInheritHandle: false.into(),
            };
            let pipe = CreateNamedPipeW(
                &HSTRING::from(name),
                PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT | PIPE_REJECT_REMOTE_CLIENTS,
                1,
                65536,
                65536,
                0,
                Some(&security),
            );
            let _ = LocalFree(HLOCAL(owner_only.0));
            if pipe == INVALID_HANDLE_VALUE {
                return Err(io::Error::last_os_error().into());
            }
            // ponytail: one request at a time. Chrome sends few, and only our own program gets this far.
            let mut file = ManuallyDrop::new(File::from_raw_handle(pipe.0));
            loop {
                if let Err(err) = ConnectNamedPipe(pipe, None) {
                    if err.code() != ERROR_PIPE_CONNECTED.to_hresult() {
                        let _ = DisconnectNamedPipe(pipe);
                        std::thread::sleep(Duration::from_millis(100));
                        continue;
                    }
                }
                let mut pid = 0;
                if GetNamedPipeClientProcessId(pipe, &mut pid).is_ok() && is_us(pid) {
                    if let Ok(mut message) = read_message(&mut *file) {
                        let mut reply = answer(&message);
                        let _ = write_message(&mut *file, &reply);
                        let _ = FlushFileBuffers(pipe);
                        zeroize::Zeroize::zeroize(&mut message);
                        zeroize::Zeroize::zeroize(&mut reply);
                    }
                }
                let _ = DisconnectNamedPipe(pipe);
            }
        }
    }

    pub fn ask(name: &str, message: &[u8]) -> io::Result<Vec<u8>> {
        const SECURITY_IDENTIFICATION: u32 = 0x0001_0000; // the other end may not act as us
        let until = Instant::now() + Duration::from_secs(5);
        let mut pipe = loop {
            match OpenOptions::new().read(true).write(true).security_qos_flags(SECURITY_IDENTIFICATION).open(name) {
                Ok(pipe) => break pipe,
                // Busy with another request: try again shortly.
                Err(err) if err.raw_os_error() != Some(ERROR_FILE_NOT_FOUND.0 as i32) && Instant::now() < until => std::thread::sleep(Duration::from_millis(20)),
                Err(err) => return Err(err),
            }
        };
        let mut pid = 0;
        unsafe { GetNamedPipeServerProcessId(HANDLE(pipe.as_raw_handle()), &mut pid) }.map_err(io::Error::other)?;
        if !is_us(pid) {
            return Err(io::ErrorKind::PermissionDenied.into());
        }
        write_message(&mut pipe, message)?;
        read_message(&mut pipe)
    }

    /// Starts the app on its own, so that Chrome closing this copy doesn't close the app too.
    pub fn start_app() -> io::Result<()> {
        const DETACHED: u32 = 0x0000_0008;
        const LEAVE_JOB: u32 = 0x0100_0000;
        let exe = std::env::current_exe()?;
        let start = |flags| Command::new(&exe).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).creation_flags(flags).spawn();
        start(DETACHED | LEAVE_JOB).or_else(|_| start(DETACHED)).map(|_| ())
    }

    pub fn set_registered(host: &str, file: Option<&str>) -> AppResult<()> {
        let key = HSTRING::from(format!(r"Software\Google\Chrome\NativeMessagingHosts\{host}"));
        let result = unsafe {
            match file {
                Some(file) => {
                    let value: Vec<u16> = file.encode_utf16().chain([0]).collect();
                    RegSetKeyValueW(HKEY_CURRENT_USER, &key, None, REG_SZ.0, Some(value.as_ptr().cast()), (value.len() * 2) as u32)
                }
                None => RegDeleteTreeW(HKEY_CURRENT_USER, &key),
            }
        };
        if result.is_err() && result != ERROR_FILE_NOT_FOUND {
            return Err(AppError::msg(format!("Chrome could not be set up: {}", windows::core::Error::from(result.to_hresult()))));
        }
        Ok(())
    }
}

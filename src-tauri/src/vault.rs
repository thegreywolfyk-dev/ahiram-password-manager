use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use parking_lot::Mutex;
use rusqlite::Connection;
use uuid::Uuid;
use zeroize::Zeroize;

use crate::backup;
use crate::clipboard;
use crate::config::{TEST_VERSION_BANNER, TEST_VERSION_BANNER_TEXT};
use crate::crypto::{
    self, check_verifier, derive_kek, format_secret_key, generate_secret_key, make_verifier,
    normalize_secret_key, unwrap_dek, vault_id_from_secret_key, wrap_dek, KdfParams, VaultKey, SALT_LEN,
};
use crate::db;
use crate::emergency_kit;
use crate::error::{AppError, AppResult};
use crate::export;
use crate::header::{
    self, VaultHeader, VAULT_FORMAT_VERSION,
};
use crate::dpapi;
use crate::hello::{self, Way};
use crate::import::{self, duplicate_key, ParsedImport};
use crate::memprotect::LockedDek;
use crate::models::*;
use crate::osinfo;
use crate::password_strength;
use crate::paths::{
    self, clear_saved_emergency_kit_path, cloud_sync_warning, local_settings_path,
    read_saved_emergency_kit_path, vault_db_path,
};
use crate::stick::{PluggedIn, StickSecret};
use crate::totp;
use crate::watchtower;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RotationInterrupt {
    None,
    AfterNextWritten,
    AfterHeaderReplaced,
    /// Key change only: stop as a power cut would, leaving every file as it is.
    CrashAfterRekeyStaged,
    CrashAfterRekeyMarker,
    CrashAfterRekeyDbReplaced,
    CrashAfterRekeyHeaderReplaced,
    /// Key change only: report an error at this point and let the app recover by itself.
    FailAfterRekeyStaged,
    FailAfterRekeyMarker,
    FailAfterRekeyDbReplaced,
}

/// Where the Emergency Kit was saved, inside the encrypted vault.
const KIT_PATH: &str = "emergency_kit_path";

pub struct PendingImport {
    pub parsed: ParsedImport,
    pub source_path: Option<PathBuf>,
}

pub struct VaultService {
    pub data_dir: PathBuf,
    conn: Option<Connection>,
    dek: Option<LockedDek>,
    summaries: Vec<ItemSummary>,
    settings: AppSettings,
    pending_imports: HashMap<String, PendingImport>,
    last_activity: i64,
    kdf_override: Option<KdfParams>,
    boot_id_override: Option<i64>,
    now_override: Option<i64>,
    restore_recovery_notice: Option<String>,
    /// Goes up with every lock, so that nothing allowed before a lock still counts after it.
    pub locks: u64,
    /// Until when Ahiram stays open for the assistant's requests while the person is away. 0 is off.
    away_until: i64,
    /// Locked for everything except requests from the assistant. Only while the person is away.
    hidden: bool,
    /// The stick that opened the vault. Pulling it out locks. Empty when something else opened it.
    opened_with: Option<PluggedIn>,
}

impl VaultService {
    pub fn new(data_dir: PathBuf) -> Self {
        // A failed recovery must be shown. The user needs to know why the vault may not open.
        let restore_recovery_notice = backup::recover_interrupted_restore(&data_dir).unwrap_or_else(|err| Some(err.to_string()));
        let _ = header::recover_header(&data_dir);
        let settings = load_local_settings(&data_dir);
        Self {
            data_dir,
            conn: None,
            dek: None,
            summaries: Vec::new(),
            settings,
            pending_imports: HashMap::new(),
            last_activity: now_secs(),
            kdf_override: None,
            boot_id_override: None,
            now_override: None,
            restore_recovery_notice,
            locks: 0,
            away_until: 0,
            hidden: false,
            opened_with: None,
        }
    }

    fn add_startup_notice(&mut self, notice: String) {
        self.restore_recovery_notice = Some(match self.restore_recovery_notice.take() {
            Some(earlier) => format!("{earlier} {notice}"),
            None => notice,
        });
    }

    pub fn for_tests(data_dir: PathBuf) -> Self {
        let mut svc = Self::new(data_dir);
        svc.kdf_override = Some(KdfParams::for_tests());
        svc
    }

    pub fn set_boot_id_for_tests(&mut self, boot_id: i64) {
        self.boot_id_override = Some(boot_id);
    }

    pub fn set_now_for_tests(&mut self, now: i64) {
        self.now_override = Some(now);
    }

    pub fn set_backup_keep_for_tests(&mut self, keep: u32) {
        self.settings.backup_keep = keep;
    }

    pub fn set_kdf_override_for_tests(&mut self, params: KdfParams) {
        self.kdf_override = Some(params);
    }

    pub fn clear_kdf_override_for_tests(&mut self) {
        self.kdf_override = None;
    }

    fn now(&self) -> i64 {
        self.now_override.unwrap_or_else(now_secs)
    }

    fn boot_id(&self) -> i64 {
        self.boot_id_override.unwrap_or_else(dpapi::current_boot_id)
    }

    pub fn status(&self) -> AppResult<VaultStatus> {
        // A repair that cannot finish must not hide the unlock screen, which offers Restore.
        let notice = match header::recover_header(&self.data_dir) {
            Ok(()) => self.restore_recovery_notice.clone(),
            Err(err) => Some(err.to_string()),
        };
        let initialized = header::header_path(&self.data_dir).exists() && vault_db_path(&self.data_dir).exists();
        let vault_id = if initialized {
            header::read_header(&self.data_dir).ok().map(|h| h.vault_id)
        } else {
            None
        };
        let hello_enabled = initialized && hello::is_on(&self.data_dir, Way::Hello);
        let stick_enabled = initialized && hello::is_on(&self.data_dir, Way::Stick);
        Ok(VaultStatus {
            initialized,
            locked: self.require_unlocked().is_err(),
            vault_id,
            hello_available: false, // asking Windows takes time, see `hello_status`
            hello_enabled,
            stick_enabled,
            hello_requires_master_password: (hello_enabled || stick_enabled) && self.master_password_due(),
            data_dir: self.data_dir.display().to_string(),
            test_version_banner: TEST_VERSION_BANNER,
            test_version_banner_text: TEST_VERSION_BANNER_TEXT.into(),
            os: osinfo::capabilities(),
            restore_safety_copy: None,
            restore_recovery_notice: notice,
        })
    }

    pub fn create_vault(&mut self, master_password: &str) -> AppResult<CreateVaultResult> {
        password_strength::require_strong(master_password)?;
        fs::create_dir_all(&self.data_dir)?;
        header::recover_header(&self.data_dir)?;
        if header::vault_artifacts_exist(&self.data_dir) {
            return Err(AppError::VaultExists);
        }
        hello::forget_all(&self.data_dir)?; // left over from a vault that is gone
        let secret_key = generate_secret_key();
        let normalized = normalize_secret_key(&secret_key)?;
        let vault_id = vault_id_from_secret_key(&normalized);
        let salt = crypto::random_bytes(SALT_LEN);
        let kdf = self.kdf_override.clone().unwrap_or_else(KdfParams::production);
        let kek = derive_kek(master_password, &secret_key, &salt, &kdf)?;
        let dek = VaultKey::generate();
        let (wrap_nonce, wrapped_dek) = wrap_dek(&kek, &dek)?;
        let (verifier_nonce, verifier_ct) = make_verifier(&dek)?;
        let created_at = now_secs();

        let header = VaultHeader {
            vault_format_version: VAULT_FORMAT_VERSION,
            vault_id: vault_id.clone(),
            salt_hex: hex::encode(&salt),
            kdf,
            wrap_nonce_hex: hex::encode(&wrap_nonce),
            wrapped_dek_hex: hex::encode(&wrapped_dek),
            verifier_nonce_hex: hex::encode(&verifier_nonce),
            verifier_ct_hex: hex::encode(&verifier_ct),
            created_at,
            last_master_password_at: created_at,
            last_boot_id: self.boot_id(),
        };
        header::write_header_atomic(&self.data_dir, &header)?;

        let conn = db::open_encrypted(&vault_db_path(&self.data_dir), &dek)?;
        db::save_settings(&conn, &AppSettings::default())?;
        db::checkpoint(&conn)?;

        dpapi::store_secret_key(&self.data_dir, &format_secret_key(&normalized))?;
        save_local_settings(&self.data_dir, &AppSettings::default())?;

        self.conn = Some(conn);
        self.dek = Some(LockedDek::new(dek));
        self.summaries.clear();
        self.settings = AppSettings::default();
        self.touch();
        let _ = self.run_daily_backup_if_needed();

        Ok(CreateVaultResult {
            secret_key: format_secret_key(&normalized),
            vault_id,
            created_at: format_unix(created_at),
        })
    }

    fn resolve_secret_key(&self, secret_key: Option<&str>, missing: &str) -> AppResult<(String, Option<String>)> {
        let provided = secret_key
            .map(str::trim)
            .filter(|value| !value.is_empty())
            .map(|value| value.to_string());
        if let Some(value) = provided {
            return Ok((value.clone(), Some(value)));
        }
        match dpapi::load_secret_key(&self.data_dir) {
            Ok(Some(stored)) => Ok((stored, None)),
            _ => Err(AppError::msg(missing)),
        }
    }

    pub fn unlock(&mut self, master_password: &str, secret_key: Option<&str>) -> AppResult<()> {
        let header = header::read_header(&self.data_dir)?;
        let (key_input, provided) = self.resolve_secret_key(
            secret_key,
            "Secret Key is required to unlock this vault on a new folder or PC",
        )?;
        let kek = derive_kek(master_password, &key_input, &header.salt()?, &header.kdf)?;
        let dek = unwrap_dek(&kek, &header.wrap_nonce()?, &header.wrapped_dek()?)?;
        check_verifier(&dek, &header.verifier_nonce()?, &header.verifier_ct()?)?;
        self.finish_unlock(dek, true)?;
        if let Some(value) = provided {
            let normalized = normalize_secret_key(&value)?;
            dpapi::store_secret_key(&self.data_dir, &format_secret_key(&normalized))?;
        }
        Ok(())
    }

    fn master_password_due(&self) -> bool {
        header::read_header(&self.data_dir).map_or(true, |header| hello::password_due(header.last_master_password_at, self.now()))
    }

    /// Needs the Master Password, so that nobody at an open vault can add a way in for later.
    pub fn begin_hello_setup(&self, way: Way, master_password: &str) -> AppResult<hello::Ticket> {
        self.verify_master_password(master_password)?;
        Ok(hello::Ticket { way, key_name: hello::key_name(&self.data_dir, way), challenge: hello::new_challenge(), locks: self.locks, stick: Vec::new() })
    }

    pub fn finish_hello_setup(&mut self, ticket: &hello::Ticket, signature: &[u8]) -> AppResult<()> {
        self.require_unlocked()?;
        self.not_locked_since(ticket)?;
        let mut header = header::read_header(&self.data_dir)?;
        let dek = self.dek.as_ref().ok_or(AppError::Locked)?;
        hello::save(&self.data_dir, &header.vault_id, ticket, signature, dek.key())?;
        header.last_master_password_at = self.now();
        header::write_header_atomic(&self.data_dir, &header)?;
        self.touch();
        Ok(())
    }

    pub fn begin_hello_unlock(&self, way: Way) -> AppResult<hello::Ticket> {
        let challenge = hello::challenge(&self.data_dir, way)?;
        if self.master_password_due() {
            return Err(AppError::msg("Enter your Master Password this time. Ahiram asks for it every two weeks."));
        }
        Ok(hello::Ticket { way, key_name: hello::key_name(&self.data_dir, way), challenge, locks: self.locks, stick: Vec::new() })
    }

    pub fn finish_hello_unlock(&mut self, ticket: &hello::Ticket, signature: &[u8]) -> AppResult<()> {
        self.not_locked_since(ticket)?;
        let header = header::read_header(&self.data_dir)?;
        let (dek, stick) = hello::open(&self.data_dir, &header.vault_id, ticket, signature)?;
        check_verifier(&dek, &header.verifier_nonce()?, &header.verifier_ct()?)?;
        // Half open would mean open without anyone watching the stick.
        if let Err(err) = self.finish_unlock(dek, false) {
            self.lock();
            return Err(err);
        }
        self.opened_with = stick;
        Ok(())
    }

    pub fn is_locked(&self) -> bool {
        self.require_unlocked().is_err()
    }

    /// The stick that has to stay in, and how often the vault had been locked when it was asked for.
    pub fn opened_with(&self) -> Option<(u64, PluggedIn)> {
        self.opened_with.clone().map(|stick| (self.locks, stick))
    }

    /// The stick is gone. Locks fully, also when the person said they are away. Says no if the vault was locked or opened
    /// in another way meanwhile.
    pub fn lock_without_stick(&mut self, locks: u64) -> bool {
        let counts = self.locks == locks && self.opened_with.is_some();
        if counts {
            self.lock();
        }
        counts
    }

    /// Right after a stick opened the vault: the next secret for it. See `hello::renew_stick`.
    pub fn renew_stick(&self, ticket: &hello::Ticket, signature: &[u8]) -> AppResult<Option<StickSecret>> {
        self.require_unlocked()?;
        self.not_locked_since(ticket)?;
        let header = header::read_header(&self.data_dir)?;
        hello::renew_stick(&self.data_dir, &header.vault_id, signature, &ticket.stick)
    }

    /// Also works when the vault was locked meanwhile, because it needs no key.
    pub fn settle_stick(&self, fresh: &StickSecret) -> AppResult<()> {
        hello::settle_stick(&self.data_dir, fresh)
    }

    pub fn turn_off_hello(&mut self, way: Way) -> AppResult<()> {
        self.require_unlocked()?;
        hello::forget(&self.data_dir, way)?;
        if way == Way::Stick {
            self.opened_with = None;
        }
        Ok(())
    }

    /// Windows can take minutes to answer. If the PC slept or was locked meanwhile, the answer no longer counts.
    fn not_locked_since(&self, ticket: &hello::Ticket) -> AppResult<()> {
        if self.locks != ticket.locks {
            return Err(AppError::msg("Ahiram was locked in the meantime. Try again."));
        }
        Ok(())
    }

    fn finish_unlock(&mut self, dek: VaultKey, full_master_password: bool) -> AppResult<()> {
        let conn = db::open_encrypted(&vault_db_path(&self.data_dir), &dek)?;
        // The vault opens, so an earlier restore needs no undoing. This must succeed, because
        // the marker would otherwise bring the old vault back at a later start.
        backup::clear_restore_marker(&self.data_dir).map_err(|err| {
            AppError::msg(format!("The vault is fine, but a leftover restore file could not be removed. Try again. {err}"))
        })?;
        self.restore_recovery_notice = None;
        self.settings = db::load_settings(&conn).unwrap_or_else(|_| load_local_settings(&self.data_dir));
        save_local_settings(&self.data_dir, &self.settings)?;
        self.dek = Some(LockedDek::new(dek));
        self.conn = Some(conn);
        self.opened_with = None;
        // The person is back.
        self.away_until = 0;
        self.hidden = false;
        if let Some(conn) = self.conn.as_ref() {
            let _ = db::purge_expired_trash(conn, self.now());
        }
        self.take_in_kit_path();
        self.reload_summaries()?;
        if full_master_password {
            let mut header = header::read_header(&self.data_dir)?;
            header.last_master_password_at = now_secs();
            header.last_boot_id = self.boot_id();
            header::write_header_atomic(&self.data_dir, &header)?;
        }
        self.touch();
        if let Err(err) = self.verify_pending_backup() {
            let _ = backup::write_last_backup_error(&self.data_dir, &err.to_string());
        }
        if let Err(err) = self.run_daily_backup_if_needed() {
            let _ = backup::write_last_backup_error(&self.data_dir, &err.to_string());
        }
        Ok(())
    }

    /// Wipe the keys first. Windows gives an app about two seconds before sleep, so nothing
    /// that can wait, such as a busy clipboard, may come before this.
    pub fn lock(&mut self) {
        self.locks += 1;
        self.opened_with = None;
        self.away_until = 0;
        self.hidden = false;
        if let Some(conn) = self.conn.take() {
            let _ = db::checkpoint(&conn);
        }
        self.dek.take();
        self.summaries.clear();
        self.forget_imports();
        clipboard::clear_copied_secret_without_waiting();
    }

    fn forget_imports(&mut self) {
        for pending in self.pending_imports.values_mut() {
            for item in &mut pending.parsed.items {
                zeroize_payload(&mut item.payload);
            }
        }
        self.pending_imports.clear();
    }

    pub fn touch(&mut self) {
        self.last_activity = now_secs();
    }

    /// The screen was locked, the window closed or nobody was here. Locks, unless the person said they are
    /// away and want to answer the assistant from elsewhere. Then only the assistant's requests still work.
    pub fn rest(&mut self) {
        if self.dek.is_none() || now_secs() >= self.away_until {
            self.lock();
        } else if !self.hidden {
            self.hidden = true;
            self.forget_imports();
            clipboard::clear_copied_secret_without_waiting();
        }
    }

    /// Stays open for the assistant for some hours. Only from the unlocked window, and never longer than a day.
    pub fn set_away(&mut self, hours: u32) -> AppResult<()> {
        self.require_unlocked()?;
        self.away_until = if hours == 0 { 0 } else { now_secs() + i64::from(hours.min(24)) * 3600 };
        Ok(())
    }

    pub fn away_until(&self) -> i64 {
        if self.away_until > now_secs() { self.away_until } else { 0 }
    }

    /// Runs one step of a request from the assistant, which also works while the person is away.
    pub fn for_assistant<T>(&mut self, step: impl FnOnce(&mut Self) -> T) -> T {
        let was = self.hidden;
        if was && now_secs() < self.away_until {
            self.hidden = false;
        }
        let out = step(self);
        self.hidden = was && self.dek.is_some();
        out
    }

    pub fn add_activity(&self, entry: &Activity) -> AppResult<()> {
        self.require_unlocked()?;
        db::add_activity(self.conn.as_ref().ok_or(AppError::Locked)?, entry)
    }

    pub fn activity(&self) -> AppResult<Vec<Activity>> {
        self.require_unlocked()?;
        db::list_activity(self.conn.as_ref().ok_or(AppError::Locked)?)
    }

    #[doc(hidden)]
    pub fn end_away_for_tests(&mut self) {
        self.away_until = 1;
    }

    pub fn maybe_autolock(&mut self) -> bool {
        if self.dek.is_none() {
            return false;
        }
        if self.hidden {
            if now_secs() >= self.away_until {
                self.lock();
            }
            return false; // the window already shows the unlock page
        }
        let minutes = self.settings.auto_lock_minutes.max(1) as i64;
        if now_secs() - self.last_activity >= minutes * 60 {
            self.rest();
            true
        } else {
            false
        }
    }

    pub fn settings(&self) -> AppResult<AppSettings> {
        Ok(self.settings.clone())
    }

    pub fn update_settings(&mut self, mut settings: AppSettings) -> AppResult<AppSettings> {
        self.require_unlocked()?;
        settings.backup_keep = settings.backup_keep.max(14);
        settings.hello_enabled = false;
        let conn = self.conn.as_ref().ok_or(AppError::Locked)?;
        db::save_settings(conn, &settings)?;
        save_local_settings(&self.data_dir, &settings)?;
        let leftover = crate::paths::hello_key_path(&self.data_dir);
        if leftover.exists() {
            let _ = fs::remove_file(leftover);
        }
        self.settings = settings.clone();
        self.touch();
        Ok(self.settings.clone())
    }

    pub fn change_master_password(
        &mut self,
        current_password: &str,
        new_password: &str,
        secret_key: Option<&str>,
    ) -> AppResult<()> {
        self.change_master_password_with_interrupt(current_password, new_password, secret_key, RotationInterrupt::None)
    }

    pub fn change_master_password_and_rotate_key(
        &mut self,
        current_password: &str,
        new_password: &str,
        secret_key: Option<&str>,
        rotate_vault_key: bool,
    ) -> AppResult<()> {
        self.change_master_password_full(
            current_password,
            new_password,
            secret_key,
            rotate_vault_key,
            RotationInterrupt::None,
        )
    }

    pub fn change_master_password_with_interrupt(
        &mut self,
        current_password: &str,
        new_password: &str,
        secret_key: Option<&str>,
        interrupt: RotationInterrupt,
    ) -> AppResult<()> {
        self.change_master_password_full(current_password, new_password, secret_key, false, interrupt)
    }

    #[doc(hidden)]
    pub fn rotate_key_with_interrupt_for_tests(
        &mut self,
        current_password: &str,
        new_password: &str,
        interrupt: RotationInterrupt,
    ) -> AppResult<()> {
        self.change_master_password_full(current_password, new_password, None, true, interrupt)
    }

    fn change_master_password_full(
        &mut self,
        current_password: &str,
        new_password: &str,
        secret_key: Option<&str>,
        rotate_vault_key: bool,
        interrupt: RotationInterrupt,
    ) -> AppResult<()> {
        self.require_unlocked()?;
        password_strength::require_strong(new_password)?;
        let mut header = header::read_header(&self.data_dir)?;
        let (key_input, _) = self.resolve_secret_key(
            secret_key,
            "Secret Key is required to change the Master Password",
        )?;
        let current_kek = derive_kek(current_password, &key_input, &header.salt()?, &header.kdf)?;
        let unwrapped = unwrap_dek(&current_kek, &header.wrap_nonce()?, &header.wrapped_dek()?)?;
        let current_dek = self.dek.as_ref().ok_or(AppError::Locked)?;
        if unwrapped.0 != *current_dek.expose() {
            return Err(AppError::AuthFailed);
        }

        let new_salt = crypto::random_bytes(SALT_LEN);
        let new_kdf = self.kdf_override.clone().unwrap_or_else(KdfParams::production);
        let new_kek = derive_kek(new_password, &key_input, &new_salt, &new_kdf)?;
        let new_dek = if rotate_vault_key {
            VaultKey::generate()
        } else {
            VaultKey::from_slice(current_dek.expose())?
        };
        let (wrap_nonce, wrapped_dek) = wrap_dek(&new_kek, &new_dek)?;
        let (verifier_nonce, verifier_ct) = make_verifier(&new_dek)?;
        header.salt_hex = hex::encode(new_salt);
        header.kdf = new_kdf;
        header.wrap_nonce_hex = hex::encode(wrap_nonce);
        header.wrapped_dek_hex = hex::encode(wrapped_dek);
        header.verifier_nonce_hex = hex::encode(verifier_nonce);
        header.verifier_ct_hex = hex::encode(verifier_ct);
        header.last_master_password_at = now_secs();

        // A new Master Password closes every other way in, and does so first: if this fails, nothing has changed yet.
        // Windows Hello and the USB stick can be turned on again.
        hello::forget_all(&self.data_dir)?;
        if rotate_vault_key {
            return self.rotate_vault_key(&header, new_dek, interrupt);
        }

        header::write_header_next_only(&self.data_dir, &header)?;
        if interrupt == RotationInterrupt::AfterNextWritten {
            return Err(AppError::msg("simulated interrupt after writing next header"));
        }
        header::promote_next_header(&self.data_dir)?;
        if interrupt == RotationInterrupt::AfterHeaderReplaced {
            return Err(AppError::msg("simulated interrupt after replacing header"));
        }
        self.touch();
        Ok(())
    }

    /// Replace the vault key. Whatever goes wrong, the files on disk decide which key is in
    /// force, and the vault is reopened with that key or locked. It is never left half open.
    fn rotate_vault_key(&mut self, header: &VaultHeader, new_dek: VaultKey, interrupt: RotationInterrupt) -> AppResult<()> {
        if let Some(conn) = self.conn.as_ref() {
            db::checkpoint(conn)?;
        }
        self.conn.take();
        let changed = self.swap_in_rekeyed_vault(header, &new_dek, interrupt);
        if changed.is_err()
            && matches!(
                interrupt,
                RotationInterrupt::CrashAfterRekeyStaged
                    | RotationInterrupt::CrashAfterRekeyMarker
                    | RotationInterrupt::CrashAfterRekeyDbReplaced
                    | RotationInterrupt::CrashAfterRekeyHeaderReplaced
            )
        {
            return changed;
        }

        let reopened = self.reopen_after_key_change(new_dek);
        match (changed, reopened) {
            // An error after the vault file was replaced is finished by the recovery step,
            // so the new password is in force and the change did succeed.
            (_, Ok(true)) => {
                self.touch();
                Ok(())
            }
            (Err(err), Ok(false)) => Err(err),
            (Ok(()), Ok(false)) => Err(AppError::msg("The vault key was not changed")),
            (_, Err(err)) => {
                self.lock();
                Err(AppError::msg(format!(
                    "The vault was locked because it could not be reopened after the key change. Unlock with your new Master Password, or the old one if that is refused. {err}"
                )))
            }
        }
    }

    fn swap_in_rekeyed_vault(&self, header: &VaultHeader, new_dek: &VaultKey, interrupt: RotationInterrupt) -> AppResult<()> {
        let stop = |points: &[RotationInterrupt], at: &str| -> AppResult<()> {
            if points.contains(&interrupt) {
                return Err(AppError::msg(format!("simulated stop {at}")));
            }
            Ok(())
        };
        let live = vault_db_path(&self.data_dir);
        let staging = header::rekey_staging_path(&self.data_dir);
        header::remove_rekey_staging(&self.data_dir)?;
        fs::copy(&live, &staging)?;
        {
            let old_dek = self.dek.as_ref().ok_or(AppError::Locked)?;
            let staged = db::open_encrypted(&staging, old_dek.key())?;
            db::rekey(&staged, new_dek)?;
            db::checkpoint(&staged)?;
        }
        // Prove that the new header opens the new file before either one goes live.
        check_verifier(new_dek, &header.verifier_nonce()?, &header.verifier_ct()?)?;
        drop(db::open_encrypted(&staging, new_dek)?);
        header::sync_file(&staging)?;
        stop(
            &[RotationInterrupt::CrashAfterRekeyStaged, RotationInterrupt::FailAfterRekeyStaged],
            "after preparing the new vault file",
        )?;

        header::write_header_next_only(&self.data_dir, header)?;
        header::write_rekey_marker(&self.data_dir, header::file_sha256(&live)?, header::file_sha256(&staging)?)?;
        stop(
            &[RotationInterrupt::CrashAfterRekeyMarker, RotationInterrupt::FailAfterRekeyMarker],
            "after writing the marker",
        )?;

        header::replace_file(&staging, &live)?;
        stop(
            &[RotationInterrupt::CrashAfterRekeyDbReplaced, RotationInterrupt::FailAfterRekeyDbReplaced],
            "after replacing the vault file",
        )?;

        header::promote_next_header(&self.data_dir)?;
        stop(&[RotationInterrupt::CrashAfterRekeyHeaderReplaced], "after replacing the header")
    }

    /// Finish or undo the change on disk, then open the vault with whichever key it now needs.
    /// Returns whether that is the new key.
    fn reopen_after_key_change(&mut self, new_dek: VaultKey) -> AppResult<bool> {
        header::recover_header(&self.data_dir)?;
        let header = header::read_header(&self.data_dir)?;
        let is_new = check_verifier(&new_dek, &header.verifier_nonce()?, &header.verifier_ct()?).is_ok();
        if is_new {
            self.dek = Some(LockedDek::new(new_dek));
        }
        let dek = self.dek.as_ref().ok_or(AppError::Locked)?;
        self.conn = Some(db::open_encrypted(&vault_db_path(&self.data_dir), dek.key())?);
        self.reload_summaries()?;
        Ok(is_new)
    }

    pub fn dek_bytes_for_tests(&self) -> AppResult<[u8; 32]> {
        let dek = self.dek.as_ref().ok_or(AppError::Locked)?;
        Ok(*dek.expose())
    }

    pub fn list_items(&self, query: Option<&str>, category: Option<&str>, tag: Option<&str>, favorites_only: bool) -> AppResult<Vec<ItemSummary>> {
        self.require_unlocked()?;
        let q = query.unwrap_or("").trim().to_lowercase();
        let mut out = Vec::new();
        for item in &self.summaries {
            if favorites_only && !item.favorite {
                continue;
            }
            if let Some(cat) = category {
                if item.category.as_str() != cat {
                    continue;
                }
            }
            if let Some(tag) = tag {
                if !item.tags.iter().any(|t| t.eq_ignore_ascii_case(tag)) {
                    continue;
                }
            }
            if !q.is_empty() {
                let hay = format!("{} {} {} {}", item.title, item.subtitle, item.url, item.tags.join(" ")).to_lowercase();
                if !hay.contains(&q) {
                    continue;
                }
            }
            out.push(item.clone());
        }
        out.sort_by(|a, b| b.updated_at.cmp(&a.updated_at));
        Ok(out)
    }

    /// The fingerprint of the key the Chrome extension holds. Kept inside the encrypted vault.
    pub fn chrome_token(&self) -> AppResult<Option<String>> {
        self.value("chrome_token")
    }

    pub fn set_chrome_token(&mut self, hash: Option<&str>) -> AppResult<()> {
        self.set_value("chrome_token", hash)
    }

    pub fn value(&self, key: &str) -> AppResult<Option<String>> {
        self.require_unlocked()?;
        db::get_value(self.conn.as_ref().ok_or(AppError::Locked)?, key)
    }

    pub fn set_value(&mut self, key: &str, value: Option<&str>) -> AppResult<()> {
        self.require_unlocked()?;
        db::set_value(self.conn.as_ref().ok_or(AppError::Locked)?, key, value)
    }

    /// The last four digits, to tell cards apart.
    pub fn card_ends(&self, id: &str) -> AppResult<String> {
        let digits: String = self.get_item(id)?.payload.card_number.chars().filter(char::is_ascii_digit).collect();
        Ok(digits[digits.len().saturating_sub(4)..].to_string())
    }

    pub fn all_tags(&self) -> AppResult<Vec<String>> {
        self.require_unlocked()?;
        let mut tags: Vec<String> = self.summaries.iter().flat_map(|i| i.tags.clone()).collect();
        tags.sort_by_key(|t| t.to_lowercase());
        tags.dedup_by(|a, b| a.eq_ignore_ascii_case(b));
        Ok(tags)
    }

    pub fn get_item(&self, id: &str) -> AppResult<VaultItem> {
        self.require_unlocked()?;
        let conn = self.conn.as_ref().ok_or(AppError::Locked)?;
        let item = db::get_item(conn, id)?;
        if item.unreadable {
            return Err(AppError::msg("This item could not be read"));
        }
        Ok(item)
    }

    pub fn get_item_detail(&self, id: &str) -> AppResult<ItemDetailView> {
        let mut item = self.get_item(id)?;
        let view = item.detail_view();
        zeroize_payload(&mut item.payload);
        Ok(view)
    }

    pub fn reveal_secret(&self, id: &str, field: &str) -> AppResult<String> {
        let mut item = self.get_item(id)?;
        let value = item
            .secret_field(field)
            .ok_or_else(|| AppError::msg("Unknown secret field"))?
            .to_string();
        zeroize_payload(&mut item.payload);
        Ok(value)
    }

    pub fn copy_secret_to_clipboard(&self, id: &str, field: &str) -> AppResult<()> {
        let settings = self.settings.clone();
        if field == "totp_code" {
            if !self.settings.totp_enabled {
                return Err(AppError::msg("Two-factor codes are turned off in Settings"));
            }
            let mut item = self.get_item(id)?;
            let code = totp::current_code(&item.payload.totp, now_secs() as u64)?;
            zeroize_payload(&mut item.payload);
            return clipboard::copy_secret(&code.code, settings.clipboard_clear_seconds);
        }
        let mut value = self.reveal_secret(id, field)?;
        let secret = matches!(
            field,
            "password" | "previous_password" | "card_number" | "card_cvv" | "card_pin" | "api_key" | "api_secret" | "license_key" | "totp" | "notes" | "codes"
        );
        let result = if secret {
            clipboard::copy_secret(&value, settings.clipboard_clear_seconds)
        } else {
            clipboard::copy_plain(&value)
        };
        value.zeroize();
        result
    }

    pub fn totp_code(&self, id: &str) -> AppResult<TotpCode> {
        if !self.settings.totp_enabled {
            return Err(AppError::msg("Two-factor codes are turned off in Settings"));
        }
        let mut item = self.get_item(id)?;
        let code = totp::current_code(&item.payload.totp, now_secs() as u64)?;
        zeroize_payload(&mut item.payload);
        Ok(code)
    }

    pub fn get_item_for_edit(&self, id: &str) -> AppResult<ItemEditView> {
        let mut item = self.get_item(id)?;
        let view = item.edit_view();
        zeroize_payload(&mut item.payload);
        Ok(view)
    }

    pub fn save_item_edit(&mut self, view: ItemEditView, secrets: ItemSecretPatch) -> AppResult<VaultItem> {
        self.require_unlocked()?;
        let mut item = if view.id.trim().is_empty() {
            VaultItem {
                id: String::new(),
                category: view.category,
                favorite: view.favorite,
                created_at: 0,
                updated_at: 0,
                unreadable: false,
                payload: ItemPayload::default(),
            }
        } else {
            self.get_item(&view.id)?
        };
        item.category = view.category;
        item.favorite = view.favorite;
        item.payload.title = view.title;
        item.payload.username = view.username;
        item.payload.url = view.url;
        item.payload.tags = view.tags;
        item.payload.cardholder = view.cardholder;
        item.payload.card_expiry = view.card_expiry;
        item.payload.linked = view.linked;
        if let Some(value) = secrets.password {
            item.payload.password = value.into();
        }
        if let Some(value) = secrets.notes {
            item.payload.notes = value.into();
        }
        if let Some(value) = secrets.totp {
            item.payload.totp = value.into();
        }
        if let Some(value) = secrets.card_number {
            item.payload.card_number = value.into();
        }
        if let Some(value) = secrets.card_cvv {
            item.payload.card_cvv = value.into();
        }
        if let Some(value) = secrets.card_pin {
            item.payload.card_pin = value.into();
        }
        if let Some(value) = secrets.api_key {
            item.payload.api_key = value.into();
        }
        if let Some(value) = secrets.api_secret {
            item.payload.api_secret = value.into();
        }
        if let Some(value) = secrets.license_key {
            item.payload.license_key = value.into();
        }
        if let Some(value) = secrets.codes {
            item.payload.codes = value.into();
        }
        self.save_item(item)
    }

    pub fn save_item(&mut self, mut item: VaultItem) -> AppResult<VaultItem> {
        self.require_unlocked()?;
        if item.unreadable {
            return Err(AppError::msg("This item could not be read and cannot be saved"));
        }
        if item.payload.title.trim().is_empty() {
            return Err(AppError::msg("Title is required"));
        }
        let now = now_secs();
        if item.id.trim().is_empty() {
            item.id = Uuid::new_v4().to_string();
            item.created_at = now;
        } else if let Ok(existing) = self.get_item(&item.id) {
            item.created_at = existing.created_at;
            if existing.payload.password != item.payload.password && !existing.payload.password.is_empty() {
                item.payload.previous_password = existing.payload.password.clone();
            }
        } else {
            item.created_at = now;
        }
        item.updated_at = now;
        let conn = self.conn.as_ref().ok_or(AppError::Locked)?;
        db::upsert_item(conn, &item)?;
        db::checkpoint(conn)?;
        self.reload_summaries()?;
        self.touch();
        Ok(item)
    }

    pub fn delete_item(&mut self, id: &str) -> AppResult<()> {
        self.require_unlocked()?;
        let conn = self.conn.as_ref().ok_or(AppError::Locked)?;
        db::delete_item_at(conn, id, self.now())?;
        self.reload_summaries()?;
        self.touch();
        Ok(())
    }

    pub fn list_trash(&self) -> AppResult<Vec<ItemSummary>> {
        self.require_unlocked()?;
        let conn = self.conn.as_ref().ok_or(AppError::Locked)?;
        let mut items = db::list_trash(conn)?;
        let summaries = items.iter().map(|i| i.summary()).collect();
        for item in &mut items {
            zeroize_payload(&mut item.payload);
        }
        Ok(summaries)
    }

    pub fn restore_item(&mut self, id: &str) -> AppResult<()> {
        self.require_unlocked()?;
        let conn = self.conn.as_ref().ok_or(AppError::Locked)?;
        db::restore_deleted_item(conn, id)?;
        self.reload_summaries()?;
        self.touch();
        Ok(())
    }

    pub fn corrupt_item_payload_for_tests(&self, id: &str) -> AppResult<()> {
        self.require_unlocked()?;
        let conn = self.conn.as_ref().ok_or(AppError::Locked)?;
        conn.execute(
            "UPDATE items SET payload = ?1 WHERE id = ?2",
            rusqlite::params!["{not-valid-json", id],
        )?;
        Ok(())
    }

    pub fn toggle_favorite(&mut self, id: &str) -> AppResult<ItemDetailView> {
        let mut item = self.get_item(id)?;
        item.favorite = !item.favorite;
        self.save_item(item)?;
        self.get_item_detail(id)
    }

    /// Puts logins in a group. An empty name goes back to sorting them by address.
    pub fn set_group(&mut self, ids: &[String], group: &str) -> AppResult<()> {
        self.require_unlocked()?;
        let group = group.trim();
        if group.chars().count() > 40 {
            return Err(AppError::msg("Use a shorter group name, up to 40 characters."));
        }
        let conn = self.conn.as_ref().ok_or(AppError::Locked)?;
        // All or nothing, and written to disk once.
        let change = conn.unchecked_transaction()?;
        for id in ids {
            let mut item = self.get_item(id)?;
            item.payload.group = group.into();
            db::upsert_item(&change, &item)?;
            zeroize_payload(&mut item.payload);
        }
        change.commit()?;
        self.reload_summaries()?;
        self.touch();
        Ok(())
    }

    pub fn watchtower(&self) -> AppResult<WatchtowerReport> {
        self.require_unlocked()?;
        let conn = self.conn.as_ref().ok_or(AppError::Locked)?;
        let mut items = db::list_items(conn)?;
        let report = watchtower::analyze(&items);
        for item in &mut items {
            zeroize_payload(&mut item.payload);
        }
        Ok(report)
    }

    pub fn preview_import(&mut self, csv_text: &str, source_path: Option<PathBuf>) -> AppResult<ImportPreview> {
        self.require_unlocked()?;
        let parsed = import::parse_csv(csv_text, now_secs())?;
        let existing = self.load_all_items()?;
        let existing_keys: HashMap<String, ()> = existing
            .iter()
            .filter_map(|i| duplicate_key(i).map(|k| (k, ())))
            .collect();
        let mut duplicates = Vec::new();
        for item in &parsed.items {
            if duplicate_key(item).as_ref().map(|k| existing_keys.contains_key(k)).unwrap_or(false) {
                duplicates.push(ImportDuplicate {
                    title: item.payload.title.clone(),
                    username: item.payload.username.clone(),
                    url: item.payload.url.clone(),
                });
            }
        }
        let sample_titles = parsed.items.iter().take(8).map(|i| i.payload.title.clone()).collect();
        let import_id = Uuid::new_v4().to_string();
        let preview = ImportPreview {
            import_id: import_id.clone(),
            format: parsed.format.clone(),
            total: parsed.items.len() + parsed.skipped,
            importable: parsed.items.len(),
            skipped: parsed.skipped,
            duplicates,
            sample_titles,
            source_path: source_path.as_ref().map(|p| p.display().to_string()),
        };
        self.pending_imports.insert(import_id, PendingImport { parsed, source_path });
        Ok(preview)
    }

    pub fn commit_import(&mut self, import_id: &str, policy: DuplicatePolicy) -> AppResult<ImportCommitResult> {
        self.require_unlocked()?;
        let pending = self
            .pending_imports
            .remove(import_id)
            .ok_or_else(|| AppError::msg("Import preview expired. Choose the CSV again."))?;
        let existing = self.load_all_items()?;
        let mut imported = 0usize;
        let mut skipped = pending.parsed.skipped;
        let mut overwritten = 0usize;
        for mut incoming in pending.parsed.items {
            let key = duplicate_key(&incoming);
            if let Some(found) = key.as_ref().and_then(|k| existing.iter().find(|i| duplicate_key(i).as_ref() == Some(k)).cloned()) {
                match policy {
                    DuplicatePolicy::Skip => {
                        skipped += 1;
                        continue;
                    }
                    DuplicatePolicy::Overwrite => {
                        let merged = import::merge_nonempty(&found, incoming);
                        self.save_item(merged)?;
                        overwritten += 1;
                        continue;
                    }
                    DuplicatePolicy::KeepBoth => {}
                }
            }
            incoming.id.clear();
            self.save_item(incoming)?;
            imported += 1;
        }
        let _ = self.run_daily_backup_if_needed();
        Ok(ImportCommitResult {
            imported,
            skipped,
            overwritten,
            source_path: pending.source_path.map(|p| p.display().to_string()),
            plaintext_csv_warning: "The CSV file on disk still contains unencrypted passwords. Delete it now if you no longer need it. Deleting a file on an SSD does not guarantee forensic erasure.".into(),
        })
    }

    pub fn create_backup(&mut self, destination: Option<&Path>) -> AppResult<BackupInfo> {
        self.require_unlocked()?;
        if let Some(conn) = self.conn.as_ref() {
            db::checkpoint(conn)?;
        }
        let dest = destination
            .map(Path::to_path_buf)
            .unwrap_or_else(|| backup::default_primary_dir(&self.data_dir, &self.settings.backup_primary_dir));
        if dest.is_file()
            || dest
                .extension()
                .and_then(|ext| ext.to_str())
                .map(|ext| ext.eq_ignore_ascii_case("db") || ext.eq_ignore_ascii_case("sbx"))
                .unwrap_or(false)
        {
            return Err(AppError::msg(
                "Choose a folder for Save backup as. Ahiram writes the backup files inside that folder.",
            ));
        }
        let prune = destination.is_none();
        let info = backup::create_backup_verified_at(
            &self.data_dir,
            &dest,
            self.settings.backup_keep,
            prune,
            self.now(),
            self.dek.as_ref().map(|d| d.key()),
        )?;
        backup::write_last_backup_error(&self.data_dir, "")?;
        Ok(info)
    }

    pub fn create_secondary_backup(&mut self) -> AppResult<BackupInfo> {
        self.require_unlocked()?;
        if self.settings.backup_secondary_dir.trim().is_empty() {
            return Err(AppError::msg("Choose a secondary backup folder first"));
        }
        if let Some(conn) = self.conn.as_ref() {
            db::checkpoint(conn)?;
        }
        let dest = PathBuf::from(&self.settings.backup_secondary_dir);
        let info = backup::create_backup_verified_at(
            &self.data_dir,
            &dest,
            self.settings.backup_keep,
            true,
            self.now(),
            self.dek.as_ref().map(|d| d.key()),
        )?;
        self.settings.last_secondary_backup_at = self.now();
        self.settings.last_secondary_reminder_at = self.now();
        if let Some(conn) = self.conn.as_ref() {
            db::save_settings(conn, &self.settings)?;
        }
        save_local_settings(&self.data_dir, &self.settings)?;
        Ok(info)
    }

    pub fn list_backups(&self) -> AppResult<Vec<BackupInfo>> {
        let dir = backup::default_primary_dir(&self.data_dir, &self.settings.backup_primary_dir);
        backup::list_backups_in(&dir)
    }

    pub fn backup_health(&self) -> BackupHealth {
        backup::health(
            &self.data_dir,
            &self.settings.backup_primary_dir,
            &self.settings.backup_secondary_dir,
            self.settings.last_secondary_backup_at,
            self.settings.last_secondary_reminder_at,
            &backup::read_pending_verify(&self.data_dir),
            self.now(),
        )
    }

    pub fn run_daily_backup_if_needed(&mut self) -> AppResult<Option<BackupInfo>> {
        if !header::header_path(&self.data_dir).exists() {
            return Ok(None);
        }
        let dest = backup::default_primary_dir(&self.data_dir, &self.settings.backup_primary_dir);
        if backup::newest_backup_is_from_day(&dest, self.now()) {
            return Ok(None);
        }
        if let Some(conn) = self.conn.as_ref() {
            let _ = db::checkpoint(conn);
        }
        let unlocked = self.dek.is_some();
        match backup::create_backup_verified_at(
            &self.data_dir,
            &dest,
            self.settings.backup_keep,
            true,
            self.now(),
            self.dek.as_ref().map(|d| d.key()),
        ) {
            Ok(info) => {
                if unlocked {
                    backup::write_pending_verify(&self.data_dir, "")?;
                } else {
                    backup::write_pending_verify(&self.data_dir, &info.path)?;
                }
                backup::write_last_backup_error(&self.data_dir, "")?;
                Ok(Some(info))
            }
            Err(err) => {
                let _ = backup::write_last_backup_error(&self.data_dir, &err.to_string());
                Err(err)
            }
        }
    }

    fn verify_pending_backup(&mut self) -> AppResult<()> {
        let pending = backup::read_pending_verify(&self.data_dir);
        if pending.trim().is_empty() {
            return Ok(());
        }
        let path = PathBuf::from(pending.trim());
        if let Some(dek) = self.dek.as_ref() {
            backup::verify_backup(&path, dek.key())?;
            backup::write_pending_verify(&self.data_dir, "")?;
        }
        Ok(())
    }

    pub fn refresh_backups_after_password_change(&mut self) -> AppResult<BackupInfo> {
        self.require_unlocked()?;
        let created = self.create_backup(None)?;
        if let Some(dek) = self.dek.as_ref() {
            backup::verify_backup(Path::new(&created.path), dek.key())?;
        }
        let keep = PathBuf::from(&created.path);
        let primary = backup::default_primary_dir(&self.data_dir, &self.settings.backup_primary_dir);
        let _ = backup::delete_backups_except(&primary, Some(&keep));
        let default_dir = crate::paths::backups_dir(&self.data_dir);
        if !backup::paths_equal(&default_dir, &primary) {
            let _ = backup::delete_backups_except(&default_dir, Some(&keep));
        }
        backup::delete_replaced_copies(&self.data_dir, &header::read_header(&self.data_dir)?.vault_id)
            .map_err(|err| AppError::msg(format!("A fresh backup was made, but an old copy of the vault could not be deleted. {err}")))?;
        if !self.settings.backup_secondary_dir.trim().is_empty() {
            let secondary = PathBuf::from(self.settings.backup_secondary_dir.trim());
            if !secondary.exists() {
                let warning = "Secondary backup folder is missing or the drive is unplugged. Old backups there were left alone.";
                let _ = backup::write_last_backup_error(&self.data_dir, warning);
                return Err(AppError::msg(warning));
            }
            let secondary_created = self.create_secondary_backup()?;
            if let Some(dek) = self.dek.as_ref() {
                backup::verify_backup(Path::new(&secondary_created.path), dek.key())?;
            }
            let _ = backup::delete_backups_except(&secondary, Some(Path::new(&secondary_created.path)));
        }
        Ok(created)
    }

    pub fn export_encrypted(&mut self, dest: &Path) -> AppResult<ExportResult> {
        self.require_unlocked()?;
        if let Some(conn) = self.conn.as_ref() {
            db::checkpoint(conn)?;
        }
        export::write_encrypted_archive(&self.data_dir, dest)?;
        Ok(ExportResult {
            path: dest.display().to_string(),
            encrypted: true,
            warning: "This archive is encrypted with your current Master Password and Secret Key.".into(),
            damaged_items: Vec::new(),
            skipped_items: Vec::new(),
            needs_skip_confirmation: false,
        })
    }

    pub fn export_plaintext_csv(&mut self, dest: &Path) -> AppResult<ExportResult> {
        self.export_plaintext_csv_with_skip(dest, false)
    }

    pub fn export_plaintext_csv_with_skip(&mut self, dest: &Path, skip_damaged: bool) -> AppResult<ExportResult> {
        self.require_unlocked()?;
        let mut items = self.load_all_items()?;
        let damaged: Vec<DamagedExportItem> = items
            .iter()
            .filter(|item| item.unreadable)
            .map(|item| DamagedExportItem {
                id: item.id.clone(),
                title: if item.payload.title.trim().is_empty() {
                    item.id.clone()
                } else {
                    item.payload.title.clone()
                },
            })
            .collect();
        if !damaged.is_empty() && !skip_damaged {
            for item in &mut items {
                zeroize_payload(&mut item.payload);
            }
            let listed = damaged
                .iter()
                .map(|item| format!("{} ({})", item.title, item.id))
                .collect::<Vec<_>>()
                .join(", ");
            return Ok(ExportResult {
                path: dest.display().to_string(),
                encrypted: false,
                warning: format!(
                    "CSV export found damaged items: {listed}. Skip them to export the rest of the vault."
                ),
                damaged_items: damaged,
                skipped_items: Vec::new(),
                needs_skip_confirmation: true,
            });
        }
        let skipped = damaged;
        items.retain(|item| !item.unreadable);
        export::write_plaintext_csv(dest, &items)?;
        for item in &mut items {
            zeroize_payload(&mut item.payload);
        }
        let mut warning = "This CSV is unencrypted. Anyone who opens the file can read every password. Delete it after use. Deleting a file on an SSD does not guarantee forensic erasure.".to_string();
        if !skipped.is_empty() {
            let listed = skipped
                .iter()
                .map(|item| format!("{} ({})", item.title, item.id))
                .collect::<Vec<_>>()
                .join(", ");
            warning.push_str(&format!(" Skipped damaged items: {listed}."));
        }
        Ok(ExportResult {
            path: dest.display().to_string(),
            encrypted: false,
            warning,
            damaged_items: skipped.clone(),
            skipped_items: skipped,
            needs_skip_confirmation: false,
        })
    }

    pub fn import_encrypted_archive(
        &mut self,
        archive: &Path,
        master_password: &str,
        secret_key: &str,
    ) -> AppResult<()> {
        if header::header_path(&self.data_dir).exists() || vault_db_path(&self.data_dir).exists() {
            return Err(AppError::msg("Encrypted import needs an empty folder with no existing vault"));
        }
        export::read_encrypted_archive(archive, &self.data_dir)?;
        self.unlock(master_password, Some(secret_key))
    }

    pub fn import_ahiram_csv_items(&mut self, items: Vec<VaultItem>) -> AppResult<usize> {
        self.require_unlocked()?;
        let mut count = 0;
        for item in items {
            self.save_item(item)?;
            count += 1;
        }
        Ok(count)
    }

    pub fn restore_backup(&mut self, backup_path: &Path) -> AppResult<()> {
        self.lock();
        backup::restore_backup(&self.data_dir, backup_path)
    }

    /// Restore a backup on this PC, prove the Secret Key and Master Password open it,
    /// then save that Secret Key with DPAPI so later unlocks do not need the Emergency Kit.
    pub fn restore_from_backup(
        &mut self,
        backup_path: &Path,
        master_password: &str,
        secret_key: &str,
    ) -> AppResult<Option<PathBuf>> {
        self.restore_from_backup_with_interrupt(
            backup_path,
            master_password,
            secret_key,
            backup::RestoreSwapInterrupt::None,
        )
    }

    pub fn restore_from_backup_with_interrupt(
        &mut self,
        backup_path: &Path,
        master_password: &str,
        secret_key: &str,
        interrupt: backup::RestoreSwapInterrupt,
    ) -> AppResult<Option<PathBuf>> {
        self.lock();
        let ext = backup_path
            .extension()
            .and_then(|s| s.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        let safety = if ext == "sbx" {
            let staging = self.data_dir.join("sbx-restore-staging");
            if staging.exists() {
                fs::remove_dir_all(&staging)?;
            }
            fs::create_dir_all(&staging)?;
            let unpacked = (|| -> AppResult<Option<PathBuf>> {
                crate::export::read_encrypted_archive(backup_path, &staging)?;
                backup::restore_backup_checked_with_interrupt(
                    &self.data_dir,
                    &vault_db_path(&staging),
                    Some(master_password),
                    Some(secret_key),
                    interrupt,
                )
            })();
            let _ = fs::remove_dir_all(&staging);
            unpacked?
        } else {
            backup::restore_backup_checked_with_interrupt(
                &self.data_dir,
                backup_path,
                Some(master_password),
                Some(secret_key),
                interrupt,
            )?
        };
        // The restored vault may have another key, which the old files can't open anyway.
        let _ = hello::forget_all(&self.data_dir);
        self.unlock(master_password, Some(secret_key))?;
        Ok(safety)
    }

    pub fn verify_master_password(&self, master_password: &str) -> AppResult<()> {
        self.require_unlocked()?;
        let header = header::read_header(&self.data_dir)?;
        let (key_input, _) = self.resolve_secret_key(
            None,
            "Secret Key is required to confirm the Master Password",
        )?;
        let kek = derive_kek(master_password, &key_input, &header.salt()?, &header.kdf)?;
        let unwrapped = unwrap_dek(&kek, &header.wrap_nonce()?, &header.wrapped_dek()?)?;
        let current_dek = self.dek.as_ref().ok_or(AppError::Locked)?;
        if unwrapped.0 != *current_dek.expose() {
            return Err(AppError::AuthFailed);
        }
        Ok(())
    }

    pub fn view_emergency_kit(&self, master_password: &str) -> AppResult<EmergencyKitView> {
        self.verify_master_password(master_password)?;
        let secret_key = dpapi::load_secret_key(&self.data_dir)?
            .ok_or_else(|| AppError::msg("Secret Key is not available on this PC. Use the printed Emergency Kit."))?;
        let header = header::read_header(&self.data_dir)?;
        Ok(EmergencyKitView {
            vault_id: header.vault_id,
            secret_key,
            created_at: format_unix(header.created_at),
            saved_path: self.value(KIT_PATH)?,
        })
    }

    pub fn emergency_kit_cloud_warning(&self, dest: &Path) -> Option<String> {
        cloud_sync_warning(dest)
    }

    pub fn save_emergency_kit(
        &mut self,
        dest: &Path,
        secret_key: Option<&str>,
        master_password: Option<&str>,
    ) -> AppResult<EmergencyKitSaveResult> {
        self.require_unlocked()?;
        let secret = zeroize::Zeroizing::new(
            dpapi::load_secret_key(&self.data_dir)?
                .ok_or_else(|| AppError::msg("Secret Key is required to save the Emergency Kit"))?,
        );
        // Writing the Secret Key to disk needs proof: the Master Password, or the Secret Key
        // itself, which the setup screen has just been shown.
        match (master_password, secret_key.map(str::trim).filter(|value| !value.is_empty())) {
            (Some(password), _) => self.verify_master_password(password)?,
            (None, Some(shown)) if normalize_secret_key(shown)? == normalize_secret_key(&secret)? => {}
            _ => return Err(AppError::msg("Enter your Master Password to save the Emergency Kit")),
        }
        let header = header::read_header(&self.data_dir)?;
        let mut kit_path = dest.to_path_buf();
        if kit_path.extension().and_then(|s| s.to_str()).unwrap_or("").is_empty() {
            kit_path.set_extension("pdf");
        }
        emergency_kit::write_emergency_kit_pdf(
            &kit_path,
            &header.vault_id,
            &secret,
            &format_unix(header.created_at),
            &self.data_dir.display().to_string(),
        )?;
        self.set_value(KIT_PATH, Some(&kit_path.display().to_string()))?;
        Ok(EmergencyKitSaveResult {
            path: kit_path.display().to_string(),
            warning: cloud_sync_warning(&kit_path),
        })
    }

    pub fn delete_emergency_kit_files(&mut self) -> AppResult<()> {
        if let Some(pdf) = self.value(KIT_PATH)?.map(PathBuf::from) {
            if pdf.exists() {
                fs::remove_file(&pdf)?;
            }
        }
        self.set_value(KIT_PATH, None)
    }

    pub fn emergency_kit_path(&self) -> PathBuf {
        self.value(KIT_PATH).ok().flatten().map(PathBuf::from).unwrap_or_default()
    }

    /// Earlier versions kept the place of the Emergency Kit in a file anyone with the disk could read.
    /// The kit holds the Secret Key, so where it is belongs inside the vault.
    fn take_in_kit_path(&mut self) {
        if let Some(path) = read_saved_emergency_kit_path(&self.data_dir) {
            if self.set_value(KIT_PATH, Some(&path.display().to_string())).is_err() {
                return; // the file stays, and the next unlock tries again
            }
        }
        let _ = clear_saved_emergency_kit_path(&self.data_dir);
    }

    pub fn stored_secret_key_available(&self) -> bool {
        dpapi::load_secret_key(&self.data_dir).ok().flatten().is_some()
    }

    pub fn verify_listed_backup_for_tests(&self, path: &str) -> AppResult<()> {
        let dek = self.dek.as_ref().ok_or(AppError::Locked)?;
        backup::verify_backup(Path::new(path), dek.key())
    }

    fn reload_summaries(&mut self) -> AppResult<()> {
        let conn = self.conn.as_ref().ok_or(AppError::Locked)?;
        self.summaries = db::list_summaries(conn)?;
        Ok(())
    }

    fn load_all_items(&self) -> AppResult<Vec<VaultItem>> {
        let conn = self.conn.as_ref().ok_or(AppError::Locked)?;
        db::list_items(conn)
    }

    fn require_unlocked(&self) -> AppResult<()> {
        if self.dek.is_none() || self.hidden {
            Err(AppError::Locked)
        } else {
            Ok(())
        }
    }
}

impl Drop for VaultService {
    fn drop(&mut self) {
        self.lock();
    }
}

fn zeroize_payload(payload: &mut ItemPayload) {
    payload.title.zeroize();
    payload.username.zeroize();
    payload.password.zeroize();
    payload.previous_password.zeroize();
    payload.group.zeroize();
    payload.url.zeroize();
    payload.notes.zeroize();
    payload.totp.zeroize();
    for tag in &mut payload.tags {
        tag.zeroize();
    }
    payload.cardholder.zeroize();
    payload.card_number.zeroize();
    payload.card_expiry.zeroize();
    payload.card_cvv.zeroize();
    payload.card_pin.zeroize();
    payload.api_key.zeroize();
    payload.api_secret.zeroize();
    payload.license_key.zeroize();
    payload.codes.zeroize();
    payload.linked.zeroize();
}

pub fn now_secs() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64
}

fn format_unix(secs: i64) -> String {
    if secs < 0 {
        return secs.to_string();
    }
    let days = secs.div_euclid(86_400);
    let tod = secs.rem_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    let hour = tod / 3600;
    let minute = (tod % 3600) / 60;
    format!("{year:04}-{month:02}-{day:02} {hour:02}:{minute:02} UTC")
}

/// Convert days since Unix epoch to a UTC civil date. Public-domain algorithm.
fn civil_from_days(days: i64) -> (i32, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    (year as i32, m as u32, d as u32)
}

fn load_local_settings(data_dir: &Path) -> AppSettings {
    let path = local_settings_path(data_dir);
    fs::read_to_string(path)
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

fn save_local_settings(data_dir: &Path, settings: &AppSettings) -> AppResult<()> {
    fs::create_dir_all(data_dir)?;
    fs::write(local_settings_path(data_dir), serde_json::to_vec_pretty(settings)?)?;
    Ok(())
}

pub type SharedVault = Mutex<VaultService>;

pub fn open_default() -> AppResult<SharedVault> {
    let (dir, notice) = paths::data_dir_with_notice()?;
    let mut vault = VaultService::new(dir);
    if let Some(notice) = notice {
        vault.add_startup_notice(notice);
    }
    Ok(Mutex::new(vault))
}

/// Lock the vault and clear any Ahiram-copied secret before the process exits.
pub fn prepare_for_exit(vault: &SharedVault) {
    vault.lock().lock();
    // The process is about to end, so a background retry would not survive. Wait here.
    let _ = clipboard::clear_copied_secret_if_unchanged();
}

pub fn delete_plaintext_csv(path: &Path) -> AppResult<()> {
    let ext = path
        .extension()
        .and_then(|s| s.to_str())
        .unwrap_or("")
        .to_ascii_lowercase();
    if ext != "csv" {
        return Err(AppError::msg("Only CSV import files can be deleted with this action"));
    }
    if !path.exists() {
        return Err(AppError::msg("CSV file was not found"));
    }
    fs::remove_file(path)?;
    Ok(())
}

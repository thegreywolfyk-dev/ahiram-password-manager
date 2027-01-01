use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::crypto::{check_verifier, VaultKey};
use crate::db;
use crate::error::{AppError, AppResult};
use crate::header::{self, VaultHeader};
use crate::models::{BackupHealth, BackupInfo};
use crate::paths::{backups_dir, secret_key_path, vault_db_path, vault_header_path};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestoreSwapInterrupt {
    None,
    AfterSafetyCopy,
    AfterDbReplaced,
    AfterHeaderReplaced,
    CrashAfterDbReplaced,
}

const DAY: i64 = 24 * 60 * 60;
const STALE_DAYS: i64 = 3;
const MONTH: i64 = 30 * DAY;
const DAILY_KEEP: usize = 14;
const MONTHLY_KEEP: usize = 6;
const BACKUP_PREFIX: &str = "strongbox-backup-";
const REPLACED_PREFIX: &str = "replaced-vault-";

pub fn timestamp_name() -> String {
    timestamp_name_at(now_secs())
}

pub fn timestamp_name_at(now: i64) -> String {
    format!("{BACKUP_PREFIX}{now}")
}

pub fn now_secs() -> i64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs() as i64
}

pub fn is_ahiram_backup_db(path: &Path) -> bool {
    backup_stamp(path).is_some() && path.with_extension("header").exists()
}

fn backup_stamp(path: &Path) -> Option<i64> {
    let name = path.file_name()?.to_str()?;
    let stem = name.strip_suffix(".db")?;
    let stamp = stem.strip_prefix(BACKUP_PREFIX)?;
    stamp.parse().ok()
}

fn meta_path(db_path: &Path) -> PathBuf {
    db_path.with_extension("meta")
}

fn write_backup_meta(db_path: &Path, created_at: i64) -> AppResult<()> {
    let body = serde_json::json!({ "created_at": created_at });
    fs::write(meta_path(db_path), serde_json::to_vec_pretty(&body)?)?;
    Ok(())
}

fn created_at_for(path: &Path) -> i64 {
    if let Ok(bytes) = fs::read(meta_path(path)) {
        if let Ok(value) = serde_json::from_slice::<serde_json::Value>(&bytes) {
            if let Some(created) = value.get("created_at").and_then(|v| v.as_i64()) {
                return created;
            }
        }
    }
    backup_stamp(path).unwrap_or(0)
}

pub fn default_primary_dir(data_dir: &Path, configured: &str) -> PathBuf {
    if configured.trim().is_empty() {
        backups_dir(data_dir)
    } else {
        PathBuf::from(configured)
    }
}

pub fn create_backup(data_dir: &Path, destination: Option<&Path>, keep: u32) -> AppResult<BackupInfo> {
    create_backup_in(data_dir, destination.unwrap_or(&backups_dir(data_dir)), keep, destination.is_none() || destination == Some(backups_dir(data_dir).as_path()))
}

pub fn create_backup_in(data_dir: &Path, dest_dir: &Path, keep: u32, prune: bool) -> AppResult<BackupInfo> {
    create_backup_in_at(data_dir, dest_dir, keep, prune, now_secs())
}

pub fn create_backup_in_at(data_dir: &Path, dest_dir: &Path, keep: u32, prune: bool, now: i64) -> AppResult<BackupInfo> {
    let source_db = vault_db_path(data_dir);
    let source_header = vault_header_path(data_dir);
    if !source_db.exists() || !source_header.exists() {
        return Err(AppError::NoVault);
    }
    if !dest_dir.exists() {
        fs::create_dir_all(dest_dir).map_err(|_| {
            AppError::msg("Backup folder is missing or the drive is unplugged")
        })?;
    }
    let stamp = timestamp_name_at(now);
    let dest_db = dest_dir.join(format!("{stamp}.db"));
    let dest_header = dest_dir.join(format!("{stamp}.header"));
    let tmp_db = dest_dir.join(format!("{stamp}.db.tmp"));
    let tmp_header = dest_dir.join(format!("{stamp}.header.tmp"));
    let write_tmp = (|| -> AppResult<()> {
        fs::copy(&source_db, &tmp_db)?;
        fs::copy(&source_header, &tmp_header)?;
        Ok(())
    })();
    if let Err(err) = write_tmp {
        let _ = fs::remove_file(&tmp_db);
        let _ = fs::remove_file(&tmp_header);
        return Err(err);
    }
    crate::header::replace_file(&tmp_db, &dest_db)?;
    crate::header::replace_file(&tmp_header, &dest_header)?;
    write_backup_meta(&dest_db, now)?;
    if prune {
        prune_backups(dest_dir, keep)?;
    }
    info_for(&dest_db)
}

pub fn create_backup_verified_at(
    data_dir: &Path,
    dest_dir: &Path,
    keep: u32,
    prune: bool,
    now: i64,
    dek: Option<&VaultKey>,
) -> AppResult<BackupInfo> {
    let source_db = vault_db_path(data_dir);
    let source_header = vault_header_path(data_dir);
    if !source_db.exists() || !source_header.exists() {
        return Err(AppError::NoVault);
    }
    if !dest_dir.exists() {
        fs::create_dir_all(dest_dir).map_err(|_| {
            AppError::msg("Backup folder is missing or the drive is unplugged")
        })?;
    }
    let stamp = timestamp_name_at(now);
    let dest_db = dest_dir.join(format!("{stamp}.db"));
    let dest_header = dest_dir.join(format!("{stamp}.header"));
    let tmp_db = dest_dir.join(format!("{stamp}.db.tmp"));
    let tmp_header = dest_dir.join(format!("{stamp}.header.tmp"));
    fs::copy(&source_db, &tmp_db)?;
    fs::copy(&source_header, &tmp_header)?;
    if let Some(dek) = dek {
        if let Err(err) = verify_backup_pair(&tmp_db, &tmp_header, dek) {
            let _ = fs::remove_file(&tmp_db);
            let _ = fs::remove_file(&tmp_header);
            return Err(err);
        }
    }
    crate::header::replace_file(&tmp_db, &dest_db)?;
    crate::header::replace_file(&tmp_header, &dest_header)?;
    write_backup_meta(&dest_db, now)?;
    if prune {
        prune_backups(dest_dir, keep)?;
    }
    info_for(&dest_db)
}

pub fn verify_backup(backup_db: &Path, dek: &VaultKey) -> AppResult<()> {
    verify_backup_pair(backup_db, &backup_db.with_extension("header"), dek)
}

pub fn verify_backup_pair(backup_db: &Path, header_path: &Path, dek: &VaultKey) -> AppResult<()> {
    if !backup_db.exists() || !header_path.exists() {
        return Err(AppError::msg("Backup is missing its .db or .header file"));
    }
    let header: VaultHeader = serde_json::from_slice(&fs::read(&header_path)?)?;
    check_verifier(dek, &header.verifier_nonce()?, &header.verifier_ct()?)?;
    let conn = db::open_encrypted(backup_db, dek)?;
    conn.query_row("SELECT count(*) FROM items", [], |r| r.get::<_, i64>(0))
        .map_err(|_| AppError::msg("Backup could not be decrypted"))?;
    db::checkpoint(&conn)?;
    Ok(())
}

pub fn pending_verify_path(data_dir: &Path) -> PathBuf {
    data_dir.join("pending_backup_verify.txt")
}

pub fn last_backup_error_path(data_dir: &Path) -> PathBuf {
    data_dir.join("last_backup_error.txt")
}

pub fn read_pending_verify(data_dir: &Path) -> String {
    fs::read_to_string(pending_verify_path(data_dir)).unwrap_or_default()
}

pub fn write_pending_verify(data_dir: &Path, path: &str) -> AppResult<()> {
    if path.trim().is_empty() {
        let p = pending_verify_path(data_dir);
        if p.exists() {
            fs::remove_file(p)?;
        }
        return Ok(());
    }
    fs::write(pending_verify_path(data_dir), path)?;
    Ok(())
}

pub fn read_last_backup_error(data_dir: &Path) -> String {
    fs::read_to_string(last_backup_error_path(data_dir)).unwrap_or_default()
}

pub fn write_last_backup_error(data_dir: &Path, message: &str) -> AppResult<()> {
    if message.trim().is_empty() {
        let p = last_backup_error_path(data_dir);
        if p.exists() {
            fs::remove_file(p)?;
        }
        return Ok(());
    }
    fs::write(last_backup_error_path(data_dir), message)?;
    Ok(())
}

pub fn list_backups_in(dir: &Path) -> AppResult<Vec<BackupInfo>> {
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if is_ahiram_backup_db(&path) {
            out.push(info_for(&path)?);
        }
    }
    out.sort_by(|a, b| b.created_at.cmp(&a.created_at));
    Ok(out)
}

pub fn list_backups(data_dir: &Path) -> AppResult<Vec<BackupInfo>> {
    list_backups_in(&backups_dir(data_dir))
}

pub fn restore_backup(data_dir: &Path, backup_path: &Path) -> AppResult<()> {
    restore_backup_checked(data_dir, backup_path, None, None).map(|_| ())
}

/// Copy the backup to a temporary folder, optionally open it with the user's
/// password and Secret Key, keep a dated safety copy of any live vault, then swap.
pub fn restore_backup_checked(
    data_dir: &Path,
    backup_path: &Path,
    master_password: Option<&str>,
    secret_key: Option<&str>,
) -> AppResult<Option<PathBuf>> {
    restore_backup_checked_with_interrupt(
        data_dir,
        backup_path,
        master_password,
        secret_key,
        RestoreSwapInterrupt::None,
    )
}

pub fn restore_backup_checked_with_interrupt(
    data_dir: &Path,
    backup_path: &Path,
    master_password: Option<&str>,
    secret_key: Option<&str>,
    interrupt: RestoreSwapInterrupt,
) -> AppResult<Option<PathBuf>> {
    if !backup_path.exists() {
        return Err(AppError::msg("Backup file not found"));
    }
    let header_src = backup_path.with_extension("header");
    if !header_src.exists() {
        return Err(AppError::msg(
            "Backup header file is missing. Restore needs both the .db and .header files.",
        ));
    }

    fs::create_dir_all(data_dir)?;
    let staging = data_dir.join(format!("restore-staging-{}", timestamp_secs()));
    if staging.exists() {
        fs::remove_dir_all(&staging)?;
    }
    fs::create_dir_all(&staging)?;
    let staged_db = vault_db_path(&staging);
    let staged_header = vault_header_path(&staging);
    let copy_result = (|| -> AppResult<()> {
        fs::copy(backup_path, &staged_db)?;
        fs::copy(&header_src, &staged_header)?;
        if let (Some(password), Some(key)) = (master_password, secret_key) {
            open_staged_vault(&staging, password, key)?;
        } else {
            // At least prove the staged database is readable SQLite/SQLCipher bytes
            // and the header parses, without replacing the live vault yet.
            let _: VaultHeader = serde_json::from_slice(&fs::read(&staged_header)?)?;
            if fs::metadata(&staged_db)?.len() < 100 {
                return Err(AppError::msg("Backup database is truncated or corrupt"));
            }
        }
        Ok(())
    })();
    if let Err(err) = copy_result {
        let _ = fs::remove_dir_all(&staging);
        return Err(err);
    }

    let safety = if vault_db_path(data_dir).exists() || vault_header_path(data_dir).exists() {
        Some(keep_safety_copy(data_dir)?)
    } else {
        None
    };

    if let Some(safety_dir) = safety.as_ref() {
        write_restore_marker(data_dir, safety_dir, "replacing")?;
    }

    let swap = (|| -> AppResult<()> {
        if interrupt == RestoreSwapInterrupt::AfterSafetyCopy {
            return Err(AppError::msg("injected restore failure after safety copy"));
        }
        replace_live_db(data_dir, &staging)?;
        if interrupt == RestoreSwapInterrupt::AfterDbReplaced {
            return Err(AppError::msg("injected restore failure after database replace"));
        }
        if interrupt == RestoreSwapInterrupt::CrashAfterDbReplaced {
            return Err(AppError::msg("simulated power cut after database replace"));
        }
        replace_live_header(data_dir, &staging)?;
        if interrupt == RestoreSwapInterrupt::AfterHeaderReplaced {
            return Err(AppError::msg("injected restore failure after header replace"));
        }
        // An unfinished key change belongs to the vault that was just replaced.
        for path in [header::rekey_marker_path(data_dir), header::header_next_path(data_dir)] {
            if path.exists() {
                fs::remove_file(path)?;
            }
        }
        header::recover_header(data_dir)?;
        Ok(())
    })();
    let _ = fs::remove_dir_all(&staging);
    if interrupt == RestoreSwapInterrupt::CrashAfterDbReplaced {
        return Err(AppError::msg("simulated power cut after database replace"));
    }
    if let Err(err) = swap {
        if let Some(safety_dir) = safety.as_ref() {
            if let Err(rollback_err) = rollback_from_safety(data_dir, safety_dir) {
                return Err(AppError::msg(format!(
                    "Restore failed: {err}. Could not put the safety copy back ({rollback_err}). Safety copy is at {}",
                    safety_dir.display()
                )));
            }
            let _ = clear_restore_marker(data_dir);
            return Err(AppError::msg(format!(
                "Restore failed: {err}. The previous vault was put back. Safety copy is at {}",
                safety_dir.display()
            )));
        }
        let _ = clear_restore_marker(data_dir);
        return Err(err);
    }
    // The restore is complete. If the marker cannot be removed now, unlocking removes it.
    let _ = clear_restore_marker(data_dir);
    Ok(safety)
}

fn restore_marker_path(data_dir: &Path) -> PathBuf {
    data_dir.join("restore-in-progress.json")
}

fn write_restore_marker(data_dir: &Path, safety: &Path, state: &str) -> AppResult<()> {
    let body = serde_json::json!({
        "safety_copy": safety.display().to_string(),
        "state": state,
    });
    header::write_file_durable(&restore_marker_path(data_dir), &serde_json::to_vec_pretty(&body)?)
}

/// Must also run once a vault has opened. A marker left behind would make a later start put
/// the old vault back over newer changes.
pub fn clear_restore_marker(data_dir: &Path) -> AppResult<()> {
    let path = restore_marker_path(data_dir);
    if path.exists() {
        fs::remove_file(path)?;
    }
    Ok(())
}

/// If a restore was interrupted after replacing vault files, put the safety copy back.
pub fn recover_interrupted_restore(data_dir: &Path) -> AppResult<Option<String>> {
    let path = restore_marker_path(data_dir);
    if !path.exists() {
        return Ok(None);
    }
    let value: serde_json::Value = serde_json::from_slice(&fs::read(&path)?).map_err(|_| {
        AppError::msg(format!(
            "A restore was interrupted and its recovery file cannot be read. If your vault does not open, restore a backup, or the newest replaced-vault folder in {}",
            data_dir.display()
        ))
    })?;
    let safety = value
        .get("safety_copy")
        .and_then(|v| v.as_str())
        .ok_or_else(|| AppError::msg("Restore recovery marker is missing the safety copy path"))?;
    let safety_dir = PathBuf::from(safety);
    if !safety_dir.exists() {
        return Err(AppError::msg(format!(
            "A restore was interrupted, but the safety copy is missing: {safety}"
        )));
    }
    rollback_from_safety(data_dir, &safety_dir)?;
    clear_restore_marker(data_dir)?;
    Ok(Some(
        "A restore was interrupted, possibly by a power cut. Ahiram put the previous vault back. Unlock with the Master Password that opened the vault before the restore.".into(),
    ))
}

fn open_staged_vault(staging: &Path, master_password: &str, secret_key: &str) -> AppResult<()> {
    let header: VaultHeader = serde_json::from_slice(&fs::read(vault_header_path(staging))?)?;
    let kek = crate::crypto::derive_kek(master_password, secret_key, &header.salt()?, &header.kdf)?;
    let dek = crate::crypto::unwrap_dek(&kek, &header.wrap_nonce()?, &header.wrapped_dek()?)?;
    check_verifier(&dek, &header.verifier_nonce()?, &header.verifier_ct()?)?;
    let conn = db::open_encrypted(&vault_db_path(staging), &dek)?;
    conn.query_row("SELECT count(*) FROM items", [], |r| r.get::<_, i64>(0))
        .map_err(|_| AppError::msg("Backup could not be decrypted"))?;
    db::checkpoint(&conn)?;
    Ok(())
}

fn keep_safety_copy(data_dir: &Path) -> AppResult<PathBuf> {
    let stamp = timestamp_secs();
    let dest = data_dir.join(format!("{REPLACED_PREFIX}{stamp}"));
    fs::create_dir_all(&dest)?;
    for name in [
        "vault.db",
        "vault.db-wal",
        "vault.db-shm",
        "vault.db-journal",
        "vault.header",
        "secret_key.dpapi",
        "vault.header.next",
        "rekey-in-progress.json",
    ] {
        let src = data_dir.join(name);
        if src.exists() {
            fs::copy(&src, dest.join(name))?;
            header::sync_file(&dest.join(name))?;
        }
    }
    Ok(dest)
}

fn replace_with_copy(src: &Path, dest: &Path) -> AppResult<()> {
    let next = dest.with_extension("restore-next");
    fs::copy(src, &next)?;
    header::sync_file(&next)?;
    header::replace_file(&next, dest)?;
    Ok(())
}

fn replace_live_db(data_dir: &Path, staging: &Path) -> AppResult<()> {
    replace_with_copy(&vault_db_path(staging), &vault_db_path(data_dir))?;
    let dest_db = vault_db_path(data_dir);
    for suffix in ["-wal", "-shm", "-journal"] {
        let p = PathBuf::from(format!("{}{suffix}", dest_db.display()));
        if p.exists() {
            fs::remove_file(p)?;
        }
    }
    Ok(())
}

fn replace_live_header(data_dir: &Path, staging: &Path) -> AppResult<()> {
    replace_with_copy(&vault_header_path(staging), &vault_header_path(data_dir))
}

fn rollback_from_safety(data_dir: &Path, safety: &Path) -> AppResult<()> {
    if safety.join("vault.db").exists() {
        replace_with_copy(&safety.join("vault.db"), &vault_db_path(data_dir))?;
    }
    if safety.join("vault.header").exists() {
        replace_with_copy(&safety.join("vault.header"), &vault_header_path(data_dir))?;
    }
    let live_key = secret_key_path(data_dir);
    let safety_key = safety.join("secret_key.dpapi");
    if safety_key.exists() {
        replace_with_copy(&safety_key, &live_key)?;
    }
    for live in [header::header_next_path(data_dir), header::rekey_marker_path(data_dir)] {
        let saved = safety.join(live.file_name().unwrap_or_default());
        if saved.exists() {
            replace_with_copy(&saved, &live)?;
        }
    }
    // The files are back. A problem they already had is reported by the next status check.
    let _ = header::recover_header(data_dir);
    Ok(())
}

fn timestamp_secs() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs()
}

pub fn delete_backups_in(dir: &Path) -> AppResult<usize> {
    delete_backups_except(dir, None)
}

pub fn delete_backups_except(dir: &Path, keep_path: Option<&Path>) -> AppResult<usize> {
    let backups = list_backups_in(dir)?;
    let mut n = 0;
    for backup in backups {
        if let Some(keep) = keep_path {
            if paths_equal(Path::new(&backup.path), keep) {
                continue;
            }
        }
        let path = PathBuf::from(&backup.path);
        if !is_ahiram_backup_db(&path) {
            continue;
        }
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(path.with_extension("header"));
        let _ = fs::remove_file(path.with_extension("meta"));
        n += 1;
    }
    Ok(n)
}

/// A restore keeps the vault it replaced. Such a copy still opens with the password of that time, so it goes together
/// with the old backups. Only copies of this same vault: another vault may have no other copy.
pub fn delete_replaced_copies(data_dir: &Path, vault_id: &str) -> AppResult<usize> {
    let mut n = 0;
    for entry in fs::read_dir(data_dir)? {
        let entry = entry?;
        let name = entry.file_name();
        let ours = name.to_str().and_then(|n| n.strip_prefix(REPLACED_PREFIX)).is_some_and(|stamp| stamp.parse::<u64>().is_ok());
        if !ours || !entry.file_type()?.is_dir() {
            continue;
        }
        let header = fs::read(vault_header_path(&entry.path())).ok().and_then(|b| serde_json::from_slice::<VaultHeader>(&b).ok());
        if header.is_some_and(|header| header.vault_id == vault_id) {
            fs::remove_dir_all(entry.path())?;
            n += 1;
        }
    }
    Ok(n)
}

pub fn health(
    data_dir: &Path,
    primary_dir: &str,
    secondary_dir: &str,
    last_secondary_backup_at: i64,
    last_secondary_reminder_at: i64,
    pending_verify: &str,
    now: i64,
) -> BackupHealth {
    let primary = default_primary_dir(data_dir, primary_dir);
    let primary_missing = !primary_dir.trim().is_empty() && !primary.exists();
    let secondary_configured = !secondary_dir.trim().is_empty();
    let secondary_missing = secondary_configured && !Path::new(secondary_dir).exists();
    let mut newest = list_backups_in(&primary)
        .ok()
        .and_then(|backups| newest_usable_created_at(&backups, now));
    if newest.is_none() {
        newest = list_backups(data_dir)
            .ok()
            .and_then(|backups| newest_usable_created_at(&backups, now));
    }
    let future_dated = has_future_dated_backup(&primary, now)
        || (!paths_equal(&primary, &backups_dir(data_dir)) && has_future_dated_backup(&backups_dir(data_dir), now));
    let newest_age_days = newest.map(|t| ((now - t).max(0)) / DAY);
    let stale = newest_age_days.map(|d| d > STALE_DAYS).unwrap_or(true);
    let secondary_reminder = secondary_configured
        && (last_secondary_backup_at == 0 || now - last_secondary_backup_at >= MONTH)
        && (last_secondary_reminder_at == 0 || now - last_secondary_reminder_at >= MONTH);
    let mut warnings = Vec::new();
    if primary_missing {
        warnings.push("Primary backup folder is missing or the drive is unplugged.".into());
    }
    if secondary_missing {
        warnings.push("Secondary backup drive is missing or unplugged.".into());
    }
    if stale {
        warnings.push("The newest encrypted backup is more than 3 days old, or no backup exists yet.".into());
    }
    if future_dated {
        warnings.push("A backup is dated in the future. It is ignored, so it does not count as today's backup.".into());
    }
    if secondary_reminder {
        warnings.push("Monthly reminder: update the secondary unplugged backup drive.".into());
    }
    if !pending_verify.is_empty() {
        warnings.push("A backup was written while the vault was locked and will be verified on the next unlock.".into());
    }
    let last_error = read_last_backup_error(data_dir);
    if !last_error.trim().is_empty() {
        warnings.push(format!("Last backup error: {}", last_error.trim()));
    }
    BackupHealth {
        newest_backup_at: newest,
        newest_age_days,
        stale,
        primary_missing,
        secondary_configured,
        secondary_missing,
        secondary_reminder,
        pending_verify: !pending_verify.is_empty(),
        warnings,
    }
}

fn prune_backups(dir: &Path, keep: u32) -> AppResult<()> {
    let backups = list_backups_in(dir)?;
    let keep_paths = retention_keep_set(&backups, keep);
    for backup in backups {
        if keep_paths.contains(&backup.path) {
            continue;
        }
        let path = PathBuf::from(&backup.path);
        let _ = fs::remove_file(&path);
        let _ = fs::remove_file(path.with_extension("header"));
        let _ = fs::remove_file(path.with_extension("meta"));
    }
    Ok(())
}

fn retention_keep_set(backups: &[BackupInfo], keep_count: u32) -> std::collections::HashSet<String> {
    let daily_keep = (keep_count as usize).max(DAILY_KEEP);
    let monthly_keep = MONTHLY_KEEP;
    let mut keep = std::collections::HashSet::new();
    let mut seen_days = std::collections::HashSet::new();
    let mut seen_months = std::collections::HashSet::new();
    for backup in backups {
        let day = backup.created_at.div_euclid(DAY);
        if seen_days.len() < daily_keep && seen_days.insert(day) {
            keep.insert(backup.path.clone());
            continue;
        }
        if seen_days.contains(&day) {
            continue;
        }
        let month = month_key(backup.created_at);
        if seen_months.len() < monthly_keep && seen_months.insert(month) {
            keep.insert(backup.path.clone());
        }
    }
    keep
}

fn month_key(secs: i64) -> (i32, u32) {
    let days = secs.div_euclid(DAY);
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64;
    let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146_096) / 365;
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if m <= 2 { y + 1 } else { y };
    (year as i32, m as u32)
}

fn info_for(path: &Path) -> AppResult<BackupInfo> {
    let meta = fs::metadata(path)?;
    Ok(BackupInfo {
        path: path.display().to_string(),
        file_name: path.file_name().and_then(|s| s.to_str()).unwrap_or("backup.db").to_string(),
        created_at: created_at_for(path),
        size_bytes: meta.len(),
    })
}

pub fn newest_backup_is_from_day(dir: &Path, now: i64) -> bool {
    let today = now.div_euclid(DAY);
    list_backups_in(dir)
        .ok()
        .map(|backups| backups.iter().any(|backup| backup.created_at.div_euclid(DAY) == today))
        .unwrap_or(false)
}

fn newest_usable_created_at(backups: &[BackupInfo], now: i64) -> Option<i64> {
    let today = now.div_euclid(DAY);
    backups
        .iter()
        .find(|backup| backup.created_at.div_euclid(DAY) <= today)
        .map(|backup| backup.created_at)
}

fn has_future_dated_backup(dir: &Path, now: i64) -> bool {
    let today = now.div_euclid(DAY);
    list_backups_in(dir)
        .ok()
        .map(|backups| backups.iter().any(|backup| backup.created_at.div_euclid(DAY) > today))
        .unwrap_or(false)
}

pub fn paths_equal(left: &Path, right: &Path) -> bool {
    #[cfg(windows)]
    {
        left.to_string_lossy().eq_ignore_ascii_case(&right.to_string_lossy())
    }
    #[cfg(not(windows))]
    {
        left == right
    }
}

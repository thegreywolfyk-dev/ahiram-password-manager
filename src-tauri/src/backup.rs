use std::fs;
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::crypto::{check_verifier, VaultKey};
use crate::db;
use crate::error::{AppError, AppResult};
use crate::header::{self, VaultHeader};
use crate::models::{BackupHealth, BackupInfo};
use crate::paths::{backups_dir, vault_db_path, vault_header_path};

const DAY: i64 = 24 * 60 * 60;
const STALE_DAYS: i64 = 3;
const MONTH: i64 = 30 * DAY;

pub fn timestamp_name() -> String {
    let secs = SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_secs();
    format!("strongbox-backup-{secs}")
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
    let stamp = timestamp_name();
    let dest_db = dest_dir.join(format!("{stamp}.db"));
    let dest_header = dest_dir.join(format!("{stamp}.header"));
    fs::copy(&source_db, &dest_db)?;
    fs::copy(&source_header, &dest_header)?;
    if prune {
        prune_backups(dest_dir, keep)?;
    }
    info_for(&dest_db)
}

pub fn verify_backup(backup_db: &Path, dek: &VaultKey) -> AppResult<()> {
    let header_path = backup_db.with_extension("header");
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

pub fn list_backups_in(dir: &Path) -> AppResult<Vec<BackupInfo>> {
    if !dir.exists() {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for entry in fs::read_dir(dir)? {
        let entry = entry?;
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) == Some("db") {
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
    if !backup_path.exists() {
        return Err(AppError::msg("Backup file not found"));
    }
    fs::create_dir_all(data_dir)?;
    let dest_db = vault_db_path(data_dir);
    for suffix in ["", "-wal", "-shm", "-journal"] {
        let p = PathBuf::from(format!("{}{suffix}", dest_db.display()));
        if p.exists() {
            fs::remove_file(p)?;
        }
    }
    fs::copy(backup_path, &dest_db)?;

    let header_src = backup_path.with_extension("header");
    if !header_src.exists() {
        return Err(AppError::msg("Backup header file is missing. Restore needs both the .db and .header files."));
    }
    fs::copy(&header_src, vault_header_path(data_dir))?;
    header::recover_header(data_dir)?;
    Ok(())
}

pub fn delete_backups_in(dir: &Path) -> AppResult<usize> {
    let backups = list_backups_in(dir)?;
    let mut n = 0;
    for backup in backups {
        let _ = fs::remove_file(&backup.path);
        let header = PathBuf::from(&backup.path).with_extension("header");
        let _ = fs::remove_file(header);
        n += 1;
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
    let mut newest = list_backups_in(&primary).ok().and_then(|b| b.first().map(|i| i.created_at));
    if newest.is_none() {
        newest = list_backups(data_dir).ok().and_then(|b| b.first().map(|i| i.created_at));
    }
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
    if secondary_reminder {
        warnings.push("Monthly reminder: update the secondary unplugged backup drive.".into());
    }
    if !pending_verify.is_empty() {
        warnings.push("A backup was written while the vault was locked and will be verified on the next unlock.".into());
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
    let mut backups = list_backups_in(dir)?;
    let keep = keep.max(1) as usize;
    if backups.len() > keep {
        for old in backups.drain(keep..) {
            let _ = fs::remove_file(&old.path);
            let header = PathBuf::from(&old.path).with_extension("header");
            let _ = fs::remove_file(header);
        }
    }
    Ok(())
}

fn info_for(path: &Path) -> AppResult<BackupInfo> {
    let meta = fs::metadata(path)?;
    let created_at = meta
        .modified()
        .ok()
        .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0);
    Ok(BackupInfo {
        path: path.display().to_string(),
        file_name: path.file_name().and_then(|s| s.to_str()).unwrap_or("backup.db").to_string(),
        created_at,
        size_bytes: meta.len(),
    })
}

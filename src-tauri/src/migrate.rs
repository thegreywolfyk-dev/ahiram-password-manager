//! Moves a vault that an older version kept inside the program folder into its own folder.
//!
//! The copy is made in a temporary folder, forced to disk, checked, and then renamed into
//! place in one step. The new folder therefore holds either no vault or a complete one.

use std::fs;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{AppError, AppResult};
use crate::paths::{backups_dir, vault_db_path, vault_header_path};
use crate::{backup, header};

const VAULT_FILES: &[&str] = &[
    "vault.db",
    "vault.db-wal",
    "vault.db-shm",
    "vault.db-journal",
    "vault.header",
    "secret_key.dpapi",
    "settings.json",
    "pending_backup_verify.txt",
    "last_backup_error.txt",
    "emergency_kit_saved_path.txt",
];
const SAFETY_COPY_PREFIX: &str = "replaced-vault-";
const MOVED_MARKER: &str = "moved-from-old-folder.json";

/// Present in the new folder until the old files are gone. The hash makes sure that only
/// the exact vault that was copied is ever deleted.
#[derive(Serialize, Deserialize)]
struct MovedMarker {
    vault_db_sha256: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MoveInterrupt {
    None,
    /// Stop as a power cut would, leaving every file as it is.
    CrashDuringCopy,
    CrashBeforeRename,
    CrashAfterRename,
}

/// Returns whether a vault was moved by this call.
pub fn migrate_legacy_vault(new_dir: &Path, legacy_dir: &Path) -> AppResult<bool> {
    migrate_legacy_vault_with_interrupt(new_dir, legacy_dir, MoveInterrupt::None)
}

pub fn migrate_legacy_vault_with_interrupt(new_dir: &Path, legacy_dir: &Path, interrupt: MoveInterrupt) -> AppResult<bool> {
    if vault_present(new_dir) || new_dir.join(MOVED_MARKER).exists() {
        remove_moved_files(new_dir, legacy_dir);
        return Ok(false);
    }
    if !vault_present(legacy_dir) && !backups_dir(legacy_dir).exists() {
        return Ok(false);
    }

    // Settle an unfinished restore or key change first. Their notes name the old folder.
    backup::recover_interrupted_restore(legacy_dir)?;
    header::recover_header(legacy_dir)?;

    // Nothing is deleted from the old folder before the rename, so a leftover temporary
    // folder is always an unfinished copy.
    let staging = sibling(new_dir, "moving")?;
    if staging.exists() {
        fs::remove_dir_all(&staging)?;
    }
    fs::create_dir_all(&staging)?;
    let copied = copy_and_check(&staging, new_dir, legacy_dir, interrupt);
    if let Err(err) = copied {
        if interrupt == MoveInterrupt::None {
            let _ = fs::remove_dir_all(&staging);
        }
        return Err(err);
    }

    if new_dir.exists() && fs::remove_dir(new_dir).is_err() {
        // It holds something, but no vault. Keep it rather than guess what it is.
        fs::rename(new_dir, sibling(new_dir, &format!("old-{}", backup::now_secs()))?)?;
    }
    fs::rename(&staging, new_dir)?;
    if interrupt == MoveInterrupt::CrashAfterRename {
        return Err(AppError::msg("simulated power cut after the rename"));
    }

    // From here on the new folder is the vault. Old files that stay behind are only untidy.
    remove_moved_files(new_dir, legacy_dir);
    Ok(true)
}

/// Tell the user when vault files are still in the old folder after a move.
pub fn leftover_notice(new_dir: &Path, legacy_dir: &Path) -> Option<String> {
    if new_dir.join(MOVED_MARKER).exists() && vault_present(legacy_dir) {
        return Some(format!(
            "Your vault was moved to {}. Vault files that could not be deleted are still in {}. Strongbox removes only the copy it moved, and will try again at the next start.",
            new_dir.display(),
            legacy_dir.display()
        ));
    }
    None
}

fn vault_present(dir: &Path) -> bool {
    vault_db_path(dir).exists() || vault_header_path(dir).exists()
}

fn sibling(dir: &Path, suffix: &str) -> AppResult<PathBuf> {
    let name = dir
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| AppError::msg("The vault folder has no name"))?;
    Ok(dir.with_file_name(format!("{name}.{suffix}")))
}

/// Everything that belongs to the vault: single files, then whole folders.
fn vault_folders(dir: &Path) -> AppResult<Vec<PathBuf>> {
    let mut folders = Vec::new();
    if backups_dir(dir).is_dir() {
        folders.push(backups_dir(dir));
    }
    for entry in fs::read_dir(dir)? {
        let path = entry?.path();
        let is_safety_copy = path
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.starts_with(SAFETY_COPY_PREFIX));
        if is_safety_copy && path.is_dir() {
            folders.push(path);
        }
    }
    Ok(folders)
}

fn copy_and_check(staging: &Path, new_dir: &Path, legacy_dir: &Path, interrupt: MoveInterrupt) -> AppResult<()> {
    for name in VAULT_FILES {
        let src = legacy_dir.join(name);
        if src.exists() {
            copy_file(&src, &staging.join(name))?;
        }
        if interrupt == MoveInterrupt::CrashDuringCopy {
            return Err(AppError::msg("simulated power cut during the copy"));
        }
    }
    for folder in vault_folders(legacy_dir)? {
        copy_folder(&folder, &staging.join(folder.file_name().unwrap_or_default()))?;
    }

    // The backup still waiting to be checked is about to move too.
    let pending = backup::read_pending_verify(legacy_dir);
    if let Ok(relative) = Path::new(pending.trim()).strip_prefix(legacy_dir) {
        backup::write_pending_verify(staging, &new_dir.join(relative).display().to_string())?;
    }

    let mut vault_db_sha256 = None;
    if vault_present(legacy_dir) {
        if !vault_db_path(staging).exists() || !vault_header_path(staging).exists() {
            return Err(AppError::msg("The vault to move is missing vault.db or vault.header"));
        }
        header::read_header(staging)?;
        vault_db_sha256 = Some(header::file_sha256(&vault_db_path(staging))?);
    }
    let marker = serde_json::to_vec_pretty(&MovedMarker { vault_db_sha256 })?;
    header::write_file_durable(&staging.join(MOVED_MARKER), &marker)?;
    if interrupt == MoveInterrupt::CrashBeforeRename {
        return Err(AppError::msg("simulated power cut before the rename"));
    }
    Ok(())
}

/// Copy one file, force it to disk, and read it back to compare.
fn copy_file(src: &Path, dest: &Path) -> AppResult<()> {
    fs::copy(src, dest)?;
    header::sync_file(dest)?;
    if header::file_sha256(src)? != header::file_sha256(dest)? {
        return Err(AppError::msg(format!("The copy of {} does not match the original", src.display())));
    }
    Ok(())
}

fn copy_folder(src: &Path, dest: &Path) -> AppResult<()> {
    fs::create_dir_all(dest)?;
    for entry in fs::read_dir(src)? {
        let from = entry?.path();
        let to = dest.join(from.file_name().unwrap_or_default());
        if from.is_dir() {
            copy_folder(&from, &to)?;
        } else {
            copy_file(&from, &to)?;
        }
    }
    Ok(())
}

/// Delete the originals of a finished move. Anything that cannot be deleted now is tried
/// again at the next start, because the marker stays until all of it is gone.
fn remove_moved_files(new_dir: &Path, legacy_dir: &Path) {
    let marker_path = new_dir.join(MOVED_MARKER);
    let Ok(bytes) = fs::read(&marker_path) else {
        return;
    };
    let Ok(marker) = serde_json::from_slice::<MovedMarker>(&bytes) else {
        return;
    };
    let legacy_db = vault_db_path(legacy_dir);
    if legacy_db.exists() && header::file_sha256(&legacy_db).ok() != marker.vault_db_sha256 {
        // Not the vault that was copied, so it is not ours to delete.
        return;
    }
    let mut clean = true;
    match vault_folders(legacy_dir) {
        Ok(folders) => {
            for folder in folders {
                clean &= fs::remove_dir_all(folder).is_ok();
            }
        }
        Err(_) => clean = !legacy_dir.exists(),
    }
    // vault.db goes last: while it exists, its hash still shows whose files these are.
    for name in VAULT_FILES.iter().rev() {
        let path = legacy_dir.join(name);
        if path.exists() {
            clean &= fs::remove_file(path).is_ok();
        }
    }
    if clean {
        let _ = fs::remove_file(marker_path);
    }
}

pub fn default_data_dir_name() -> &'static str {
    "StrongboxData"
}

pub fn legacy_program_dir_name() -> &'static str {
    "Strongbox"
}

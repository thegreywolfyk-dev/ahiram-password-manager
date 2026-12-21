use std::fs;
use std::path::Path;

use sha2::{Digest, Sha256};

use crate::error::{AppError, AppResult};
use crate::header;
use crate::paths::{backups_dir, secret_key_path, vault_db_path, vault_header_path};

const VAULT_FILES: &[&str] = &[
    "vault.db",
    "vault.db-wal",
    "vault.db-shm",
    "vault.db-journal",
    "vault.header",
    "vault.header.next",
    "vault.header.bak",
    "vault.rekey.db",
    "secret_key.dpapi",
    "settings.json",
    "hello_dek.dpapi",
    "pending_backup_verify.txt",
    "last_backup_error.txt",
    "restore-in-progress.json",
    "emergency_kit_saved_path.txt",
];

pub fn migrate_legacy_vault(new_dir: &Path, legacy_dir: &Path) -> AppResult<bool> {
    migrate_legacy_vault_inner(new_dir, legacy_dir, false)
}

/// Test-only entry that can stop after the copy and before the old files are removed.
#[doc(hidden)]
pub fn migrate_legacy_vault_failing_after_copy_for_tests(new_dir: &Path, legacy_dir: &Path) -> AppResult<bool> {
    migrate_legacy_vault_inner(new_dir, legacy_dir, true)
}

fn migrate_legacy_vault_inner(new_dir: &Path, legacy_dir: &Path, fail_after_partial_copy: bool) -> AppResult<bool> {
    if vault_present(new_dir) {
        return Ok(false);
    }
    if !legacy_has_vault_or_backups(legacy_dir) {
        return Ok(false);
    }

    fs::create_dir_all(new_dir)?;
    let copy_result = copy_legacy_into_new(new_dir, legacy_dir);
    if let Err(err) = copy_result {
        let _ = remove_migrated_files(new_dir);
        return Err(err);
    }
    if fail_after_partial_copy {
        let _ = remove_migrated_files(new_dir);
        return Err(AppError::msg("simulated migration failure after partial copy"));
    }
    if let Err(err) = verify_migrated_copy(new_dir, legacy_dir) {
        let _ = remove_migrated_files(new_dir);
        return Err(err);
    }
    remove_migrated_files(legacy_dir)?;
    Ok(true)
}

fn vault_present(dir: &Path) -> bool {
    vault_db_path(dir).exists() || vault_header_path(dir).exists()
}

fn legacy_has_vault_or_backups(dir: &Path) -> bool {
    vault_present(dir) || backups_dir(dir).exists()
}

fn copy_legacy_into_new(new_dir: &Path, legacy_dir: &Path) -> AppResult<()> {
    for name in VAULT_FILES {
        let src = legacy_dir.join(name);
        if src.exists() {
            fs::copy(&src, new_dir.join(name))?;
        }
    }
    let src_backups = backups_dir(legacy_dir);
    if src_backups.exists() {
        copy_dir(&src_backups, &backups_dir(new_dir))?;
    }
    Ok(())
}

fn copy_dir(src: &Path, dest: &Path) -> AppResult<()> {
    fs::create_dir_all(dest)?;
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let from = entry.path();
        let to = dest.join(entry.file_name());
        if from.is_dir() {
            copy_dir(&from, &to)?;
        } else {
            fs::copy(&from, &to)?;
        }
    }
    Ok(())
}

fn verify_migrated_copy(new_dir: &Path, legacy_dir: &Path) -> AppResult<()> {
    if vault_present(legacy_dir) {
        if !vault_db_path(new_dir).exists() || !vault_header_path(new_dir).exists() {
            return Err(AppError::msg("Migrated vault is missing vault.db or vault.header"));
        }
        let _: crate::header::VaultHeader = serde_json::from_slice(&fs::read(vault_header_path(new_dir))?)?;
        if fs::metadata(vault_db_path(new_dir))?.len() < 100 {
            return Err(AppError::msg("Migrated vault database is truncated"));
        }
        if file_hash(&vault_db_path(new_dir))? != file_hash(&vault_db_path(legacy_dir))? {
            return Err(AppError::msg("Migrated vault database does not match the original"));
        }
        if file_hash(&vault_header_path(new_dir))? != file_hash(&vault_header_path(legacy_dir))? {
            return Err(AppError::msg("Migrated vault header does not match the original"));
        }
        if secret_key_path(legacy_dir).exists()
            && file_hash(&secret_key_path(new_dir))? != file_hash(&secret_key_path(legacy_dir))?
        {
            return Err(AppError::msg("Migrated Secret Key file does not match the original"));
        }
        header::read_header(new_dir)?;
    }
    verify_backups(&backups_dir(new_dir), &backups_dir(legacy_dir))?;
    Ok(())
}

fn verify_backups(new_backups: &Path, legacy_backups: &Path) -> AppResult<()> {
    if !legacy_backups.exists() {
        return Ok(());
    }
    if !new_backups.exists() {
        return Err(AppError::msg("Migrated backups folder is missing"));
    }
    verify_copied_tree(legacy_backups, new_backups)
}

fn verify_copied_tree(src: &Path, dest: &Path) -> AppResult<()> {
    for entry in fs::read_dir(src)? {
        let entry = entry?;
        let from = entry.path();
        let to = dest.join(entry.file_name());
        if from.is_dir() {
            if !to.is_dir() {
                return Err(AppError::msg("A migrated backup folder is missing"));
            }
            verify_copied_tree(&from, &to)?;
        } else if !to.exists() || file_hash(&from)? != file_hash(&to)? {
            return Err(AppError::msg("A migrated backup file does not match the original"));
        }
    }
    Ok(())
}

fn file_hash(path: &Path) -> AppResult<[u8; 32]> {
    let bytes = fs::read(path)?;
    let digest = Sha256::digest(&bytes);
    let mut out = [0u8; 32];
    out.copy_from_slice(&digest);
    Ok(out)
}

fn remove_migrated_files(dir: &Path) -> AppResult<()> {
    for name in VAULT_FILES {
        let path = dir.join(name);
        if path.exists() {
            fs::remove_file(path)?;
        }
    }
    let backups = backups_dir(dir);
    if backups.exists() {
        fs::remove_dir_all(backups)?;
    }
    Ok(())
}

pub fn default_data_dir_name() -> &'static str {
    "StrongboxData"
}

pub fn legacy_program_dir_name() -> &'static str {
    "Strongbox"
}

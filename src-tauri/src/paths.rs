use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use crate::error::AppResult;

/// Data directory for the vault. Override with `STRONGBOX_DATA_DIR` in debug builds only.
pub fn data_dir() -> AppResult<PathBuf> {
    #[cfg(debug_assertions)]
    if let Ok(custom) = env::var("STRONGBOX_DATA_DIR") {
        let path = PathBuf::from(custom);
        fs::create_dir_all(&path)?;
        return Ok(path);
    }
    let base = dirs::data_local_dir().ok_or_else(|| crate::error::AppError::msg("Could not resolve LocalAppData"))?;
    let path = base.join(crate::migrate::default_data_dir_name());
    let legacy = base.join(crate::migrate::legacy_program_dir_name());
    fs::create_dir_all(&path)?;
    match crate::migrate::migrate_legacy_vault(&path, &legacy) {
        Ok(_) => Ok(path),
        Err(_) if vault_db_path(&legacy).exists()
            || vault_header_path(&legacy).exists()
            || backups_dir(&legacy).exists() =>
        {
            // Keep using the original vault if the copy or verification did not finish.
            Ok(legacy)
        }
        Err(err) => Err(err),
    }
}

pub fn vault_db_path(dir: &Path) -> PathBuf {
    dir.join("vault.db")
}

pub fn vault_header_path(dir: &Path) -> PathBuf {
    dir.join("vault.header")
}

pub fn local_settings_path(dir: &Path) -> PathBuf {
    dir.join("settings.json")
}

pub fn backups_dir(dir: &Path) -> PathBuf {
    dir.join("backups")
}

pub fn secret_key_path(dir: &Path) -> PathBuf {
    dir.join("secret_key.dpapi")
}

pub fn hello_key_path(dir: &Path) -> PathBuf {
    dir.join("hello_dek.dpapi")
}

pub fn emergency_kit_saved_path_file(data_dir: &Path) -> PathBuf {
    data_dir.join("emergency_kit_saved_path.txt")
}

pub fn read_saved_emergency_kit_path(data_dir: &Path) -> Option<PathBuf> {
    let text = fs::read_to_string(emergency_kit_saved_path_file(data_dir)).ok()?;
    let trimmed = text.trim();
    if trimmed.is_empty() {
        None
    } else {
        Some(PathBuf::from(trimmed))
    }
}

pub fn write_saved_emergency_kit_path(data_dir: &Path, kit_path: &Path) -> AppResult<()> {
    fs::write(emergency_kit_saved_path_file(data_dir), kit_path.display().to_string())?;
    Ok(())
}

pub fn clear_saved_emergency_kit_path(data_dir: &Path) -> AppResult<()> {
    let path = emergency_kit_saved_path_file(data_dir);
    if path.exists() {
        fs::remove_file(path)?;
    }
    Ok(())
}

/// Warn when a chosen Emergency Kit path looks like a cloud-synced folder.
pub fn cloud_sync_warning(path: &Path) -> Option<String> {
    let text = path.to_string_lossy().to_ascii_lowercase().replace('\\', "/");
    let markers = [
        "onedrive",
        "dropbox",
        "google drive",
        "googledrive",
        "icloud drive",
        "icloud",
    ];
    if markers.iter().any(|marker| text.contains(marker)) {
        return Some(
            "This folder looks like a cloud-synced folder (OneDrive, Dropbox, Google Drive, or iCloud). Do not store the Emergency Kit there. Choose a local folder that is not synced.".into(),
        );
    }
    if let Some(docs) = dirs::document_dir() {
        if path.starts_with(&docs) {
            return Some(
                "Documents is often synced by OneDrive or another cloud service. Do not store the Emergency Kit in a synced Documents folder. Choose a local folder that is not synced.".into(),
            );
        }
    }
    None
}

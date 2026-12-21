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
    let path = base.join("Strongbox");
    fs::create_dir_all(&path)?;
    Ok(path)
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

/// Emergency Kit is stored outside the vault folder so a copied vault directory is not enough.
pub fn emergency_kit_dir(data_dir: &Path) -> AppResult<PathBuf> {
    let default_dir = dirs::data_local_dir().map(|p| p.join("Strongbox"));
    let custom = {
        #[cfg(debug_assertions)]
        {
            env::var("STRONGBOX_DATA_DIR").is_ok() || default_dir.as_ref() != Some(&data_dir.to_path_buf())
        }
        #[cfg(not(debug_assertions))]
        {
            default_dir.as_ref() != Some(&data_dir.to_path_buf())
        }
    };
    if custom {
        let parent = data_dir.parent().unwrap_or(data_dir);
        let path = parent.join(format!(
            "{}-emergency-kit",
            data_dir.file_name().and_then(|s| s.to_str()).unwrap_or("strongbox")
        ));
        fs::create_dir_all(&path)?;
        return Ok(path);
    }
    let docs = dirs::document_dir().unwrap_or_else(|| data_dir.to_path_buf());
    let path = docs.join("Strongbox Emergency Kit");
    fs::create_dir_all(&path)?;
    Ok(path)
}

pub fn emergency_kit_path(data_dir: &Path) -> AppResult<PathBuf> {
    Ok(emergency_kit_dir(data_dir)?.join("Strongbox-Emergency-Kit.pdf"))
}

pub fn emergency_kit_html_path(data_dir: &Path) -> AppResult<PathBuf> {
    Ok(emergency_kit_dir(data_dir)?.join("Strongbox-Emergency-Kit.html"))
}

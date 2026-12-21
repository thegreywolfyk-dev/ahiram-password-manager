use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::crypto::KdfParams;
use crate::error::{AppError, AppResult};

pub const VAULT_FORMAT_VERSION: u32 = 1;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VaultHeader {
    pub vault_format_version: u32,
    pub vault_id: String,
    pub salt_hex: String,
    pub kdf: KdfParams,
    pub wrap_nonce_hex: String,
    pub wrapped_dek_hex: String,
    pub verifier_nonce_hex: String,
    pub verifier_ct_hex: String,
    pub created_at: i64,
    pub last_master_password_at: i64,
    pub last_boot_id: i64,
}

impl VaultHeader {
    pub fn salt(&self) -> AppResult<Vec<u8>> {
        hex::decode(&self.salt_hex).map_err(|_| AppError::msg("Corrupt vault header salt"))
    }
    pub fn wrap_nonce(&self) -> AppResult<Vec<u8>> {
        hex::decode(&self.wrap_nonce_hex).map_err(|_| AppError::msg("Corrupt vault header"))
    }
    pub fn wrapped_dek(&self) -> AppResult<Vec<u8>> {
        hex::decode(&self.wrapped_dek_hex).map_err(|_| AppError::msg("Corrupt vault header"))
    }
    pub fn verifier_nonce(&self) -> AppResult<Vec<u8>> {
        hex::decode(&self.verifier_nonce_hex).map_err(|_| AppError::msg("Corrupt vault header"))
    }
    pub fn verifier_ct(&self) -> AppResult<Vec<u8>> {
        hex::decode(&self.verifier_ct_hex).map_err(|_| AppError::msg("Corrupt vault header"))
    }
}

pub fn header_path(data_dir: &Path) -> PathBuf {
    data_dir.join("vault.header")
}

pub fn header_next_path(data_dir: &Path) -> PathBuf {
    data_dir.join("vault.header.next")
}

pub fn header_bak_path(data_dir: &Path) -> PathBuf {
    data_dir.join("vault.header.bak")
}

pub fn read_header(data_dir: &Path) -> AppResult<VaultHeader> {
    recover_header(data_dir)?;
    let bytes = fs::read(header_path(data_dir)).map_err(|_| AppError::NoVault)?;
    let header: VaultHeader = serde_json::from_slice(&bytes)?;
    if header.vault_format_version > VAULT_FORMAT_VERSION {
        return Err(AppError::msg("This vault was created by a newer Strongbox version"));
    }
    Ok(header)
}

pub fn write_header_atomic(data_dir: &Path, header: &VaultHeader) -> AppResult<()> {
    fs::create_dir_all(data_dir)?;
    let next = header_next_path(data_dir);
    let dest = header_path(data_dir);
    let bak = header_bak_path(data_dir);
    let json = serde_json::to_vec_pretty(header)?;
    {
        let mut file = fs::File::create(&next)?;
        file.write_all(&json)?;
        file.sync_all()?;
    }
    if dest.exists() {
        if bak.exists() {
            fs::remove_file(&bak)?;
        }
        fs::rename(&dest, &bak)?;
    }
    fs::rename(&next, &dest)?;
    if bak.exists() {
        fs::remove_file(&bak)?;
    }
    Ok(())
}

/// If a rotation was interrupted, restore a readable header so the vault is never left without one.
pub fn recover_header(data_dir: &Path) -> AppResult<()> {
    let dest = header_path(data_dir);
    let bak = header_bak_path(data_dir);
    let next = header_next_path(data_dir);
    if dest.exists() {
        if next.exists() {
            let _ = fs::remove_file(&next);
        }
        return Ok(());
    }
    if bak.exists() {
        fs::rename(&bak, &dest)?;
        if next.exists() {
            let _ = fs::remove_file(&next);
        }
        return Ok(());
    }
    if next.exists() {
        fs::rename(&next, &dest)?;
    }
    Ok(())
}

pub fn write_header_next_only(data_dir: &Path, header: &VaultHeader) -> AppResult<()> {
    let next = header_next_path(data_dir);
    let json = serde_json::to_vec_pretty(header)?;
    let mut file = fs::File::create(&next)?;
    file.write_all(&json)?;
    file.sync_all()?;
    Ok(())
}

pub fn promote_next_header(data_dir: &Path) -> AppResult<()> {
    let dest = header_path(data_dir);
    let bak = header_bak_path(data_dir);
    let next = header_next_path(data_dir);
    if dest.exists() {
        if bak.exists() {
            fs::remove_file(&bak)?;
        }
        fs::rename(&dest, &bak)?;
    }
    fs::rename(&next, &dest)?;
    Ok(())
}

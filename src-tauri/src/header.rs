use std::fs;
use std::io::Write;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use sha2::{Digest, Sha256};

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
    header.kdf.validate()?;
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
    replace_file(&next, &dest)?;
    if bak.exists() {
        let _ = fs::remove_file(&bak);
    }
    Ok(())
}

/// Replace `dest` with `from` in one step. On Windows this uses MoveFileEx with
/// MOVEFILE_REPLACE_EXISTING so `vault.header` is never missing between two renames.
pub fn replace_file(from: &Path, dest: &Path) -> AppResult<()> {
    #[cfg(windows)]
    {
        use std::os::windows::ffi::OsStrExt;
        use windows::core::PCWSTR;
        use windows::Win32::Storage::FileSystem::{
            MoveFileExW, MOVEFILE_REPLACE_EXISTING, MOVEFILE_WRITE_THROUGH,
        };
        let from_w: Vec<u16> = from.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        let dest_w: Vec<u16> = dest.as_os_str().encode_wide().chain(std::iter::once(0)).collect();
        unsafe {
            MoveFileExW(
                PCWSTR(from_w.as_ptr()),
                PCWSTR(dest_w.as_ptr()),
                MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
            )
            .map_err(|e| AppError::msg(format!("Could not replace {}: {e}", dest.display())))?;
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        fs::rename(from, dest)?;
        Ok(())
    }
}

/// Force a file's contents to disk, so a power cut cannot leave it empty or partial.
pub fn sync_file(path: &Path) -> AppResult<()> {
    fs::OpenOptions::new().write(true).open(path)?.sync_all()?;
    Ok(())
}

/// Write a small file so that it is either complete on disk or not there at all.
pub fn write_file_durable(path: &Path, bytes: &[u8]) -> AppResult<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let tmp = PathBuf::from(tmp);
    let mut file = fs::File::create(&tmp)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    replace_file(&tmp, path)
}

pub fn file_sha256(path: &Path) -> AppResult<String> {
    Ok(hex::encode(Sha256::digest(fs::read(path)?)))
}

pub fn rekey_staging_path(data_dir: &Path) -> PathBuf {
    data_dir.join("vault.rekey.db")
}

/// Remove an unfinished re-encrypted copy together with its journal. SQLite would replay a
/// journal left by an earlier attempt into the next copy and damage it.
pub fn remove_rekey_staging(data_dir: &Path) -> AppResult<()> {
    for suffix in ["", "-journal", "-wal", "-shm"] {
        let mut path = rekey_staging_path(data_dir).into_os_string();
        path.push(suffix);
        let path = PathBuf::from(path);
        if path.exists() {
            fs::remove_file(path)?;
        }
    }
    Ok(())
}

pub fn rekey_marker_path(data_dir: &Path) -> PathBuf {
    data_dir.join("rekey-in-progress.json")
}

/// Hashes of the vault file before and after a key change. Because `vault.db` is replaced
/// in one step, its hash says which key it needs, whatever happened in between.
#[derive(Debug, Serialize, Deserialize)]
struct RekeyMarker {
    old_db_sha256: String,
    new_db_sha256: String,
}

pub fn write_rekey_marker(data_dir: &Path, old_db_sha256: String, new_db_sha256: String) -> AppResult<()> {
    let marker = RekeyMarker { old_db_sha256, new_db_sha256 };
    write_file_durable(&rekey_marker_path(data_dir), &serde_json::to_vec_pretty(&marker)?)
}

/// Finish or undo a key change that stopped partway. The new key exists only in
/// `vault.header.next`, so that file is never removed unless `vault.db` is still the old one.
fn recover_interrupted_rekey(data_dir: &Path) -> AppResult<()> {
    let marker_path = rekey_marker_path(data_dir);
    if !marker_path.exists() {
        // Without a marker nothing went live, so a leftover copy is only an unfinished attempt.
        let _ = remove_rekey_staging(data_dir);
        return Ok(());
    }
    let next = header_next_path(data_dir);
    let marker: RekeyMarker = serde_json::from_slice(&fs::read(&marker_path)?).map_err(|_| {
        AppError::msg("A vault key change was interrupted and its recovery file cannot be read. Nothing was deleted.")
    })?;
    let db_hash = file_sha256(&data_dir.join("vault.db"))?;
    if db_hash == marker.new_db_sha256 {
        if next.exists() {
            replace_file(&next, &header_path(data_dir))?;
        }
    } else if db_hash == marker.old_db_sha256 {
        if next.exists() {
            fs::remove_file(&next)?;
        }
    } else if next.exists() {
        return Err(AppError::msg(
            "A vault key change was interrupted and the vault file is not one Strongbox recognizes. Nothing was deleted. Restore from a backup.",
        ));
    }
    remove_rekey_staging(data_dir)?;
    fs::remove_file(marker_path)?;
    Ok(())
}

pub fn vault_artifacts_exist(data_dir: &Path) -> bool {
    header_path(data_dir).exists()
        || header_bak_path(data_dir).exists()
        || header_next_path(data_dir).exists()
        || data_dir.join("vault.db").exists()
}

/// If a rotation was interrupted, restore a readable header so the vault is never left without one.
pub fn recover_header(data_dir: &Path) -> AppResult<()> {
    recover_interrupted_rekey(data_dir)?;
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
    replace_file(&next, &dest)?;
    if bak.exists() {
        let _ = fs::remove_file(&bak);
    }
    Ok(())
}

/// Simulate the old two-rename gap: `vault.header` moved aside, replacement not yet in place.
pub fn simulate_interrupted_header_gap(data_dir: &Path) -> AppResult<()> {
    let dest = header_path(data_dir);
    let bak = header_bak_path(data_dir);
    if bak.exists() {
        fs::remove_file(&bak)?;
    }
    fs::rename(&dest, &bak)?;
    Ok(())
}

use std::fs;
use std::io::{Read, Write};
use std::path::Path;

use crate::error::{AppError, AppResult};
use crate::models::VaultItem;
use crate::paths::{vault_db_path, vault_header_path};

const MAGIC: &[u8; 8] = b"SBXEXP01";

pub fn write_encrypted_archive(data_dir: &Path, dest: &Path) -> AppResult<()> {
    let header = fs::read(vault_header_path(data_dir))?;
    let db = fs::read(vault_db_path(data_dir))?;
    if let Some(parent) = dest.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut file = fs::File::create(dest)?;
    file.write_all(MAGIC)?;
    file.write_all(&(header.len() as u32).to_le_bytes())?;
    file.write_all(&header)?;
    file.write_all(&(db.len() as u64).to_le_bytes())?;
    file.write_all(&db)?;
    file.sync_all()?;
    Ok(())
}

pub fn read_encrypted_archive(src: &Path, dest_dir: &Path) -> AppResult<()> {
    let mut file = fs::File::open(src)?;
    let mut magic = [0u8; 8];
    file.read_exact(&mut magic)?;
    if &magic != MAGIC {
        return Err(AppError::msg("This file is not a Strongbox encrypted export"));
    }
    let mut header_len = [0u8; 4];
    file.read_exact(&mut header_len)?;
    let header_len = u32::from_le_bytes(header_len) as usize;
    if header_len == 0 || header_len > 1_000_000 {
        return Err(AppError::msg("Encrypted export header is invalid"));
    }
    let mut header = vec![0u8; header_len];
    file.read_exact(&mut header)?;
    let mut db_len = [0u8; 8];
    file.read_exact(&mut db_len)?;
    let db_len = u64::from_le_bytes(db_len) as usize;
    if db_len == 0 || db_len > 512 * 1024 * 1024 {
        return Err(AppError::msg("Encrypted export database is invalid"));
    }
    let mut db = vec![0u8; db_len];
    file.read_exact(&mut db)?;
    fs::create_dir_all(dest_dir)?;
    fs::write(vault_header_path(dest_dir), header)?;
    fs::write(vault_db_path(dest_dir), db)?;
    Ok(())
}

pub fn write_plaintext_csv(path: &Path, items: &[VaultItem]) -> AppResult<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let mut writer = csv::Writer::from_path(path)?;
    writer.write_record([
        "id", "category", "favorite", "created_at", "updated_at", "title", "username", "password",
        "url", "notes", "totp", "tags", "cardholder", "card_number", "card_expiry", "card_cvv",
        "card_pin", "api_key", "api_secret", "license_key", "codes", "group",
    ])?;
    for item in items {
        writer.write_record([
            item.id.as_str(),
            item.category.as_str(),
            if item.favorite { "true" } else { "false" },
            &item.created_at.to_string(),
            &item.updated_at.to_string(),
            item.payload.title.as_str(),
            item.payload.username.as_str(),
            item.payload.password.as_str(),
            item.payload.url.as_str(),
            item.payload.notes.as_str(),
            item.payload.totp.as_str(),
            &item.payload.tags.join(";"),
            item.payload.cardholder.as_str(),
            item.payload.card_number.as_str(),
            item.payload.card_expiry.as_str(),
            item.payload.card_cvv.as_str(),
            item.payload.card_pin.as_str(),
            item.payload.api_key.as_str(),
            item.payload.api_secret.as_str(),
            item.payload.license_key.as_str(),
            item.payload.codes.as_str(),
            item.payload.group.as_str(),
        ])?;
    }
    writer.flush()?;
    Ok(())
}

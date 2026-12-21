use std::path::Path;

use rusqlite::{params, Connection, OptionalExtension};

use crate::crypto::VaultKey;
use crate::error::{AppError, AppResult};
use crate::models::{AppSettings, Category, ItemPayload, VaultItem};

pub fn open_encrypted(path: &Path, dek: &VaultKey) -> AppResult<Connection> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent)?;
    }
    let conn = Connection::open(path)?;
    let key_hex = hex::encode(dek.0);
    conn.pragma_update(None, "key", format!("x'{key_hex}'"))
        .map_err(|e| AppError::msg(format!("SQLCipher key failed: {e}")))?;
    conn.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get::<_, i64>(0))
        .map_err(|_| AppError::AuthFailed)?;
    conn.execute_batch(
        "
        PRAGMA foreign_keys = ON;
        PRAGMA journal_mode = DELETE;
        PRAGMA secure_delete = ON;
        PRAGMA temp_store = MEMORY;
        PRAGMA cipher_memory_security = ON;
        ",
    )?;
    // SQLCipher HMAC-checks pages as they are read. Force a full-file check so a
    // tampered unused/middle page cannot open as if the vault were intact.
    let integrity: String = conn
        .query_row("PRAGMA cipher_integrity_check", [], |r| r.get(0))
        .or_else(|_| conn.query_row("PRAGMA integrity_check", [], |r| r.get(0)))
        .map_err(|_| AppError::AuthFailed)?;
    if !integrity.eq_ignore_ascii_case("ok") {
        return Err(AppError::AuthFailed);
    }
    migrate(&conn)?;
    Ok(conn)
}

pub fn rekey(conn: &Connection, new_dek: &VaultKey) -> AppResult<()> {
    let key_hex = hex::encode(new_dek.0);
    conn.pragma_update(None, "rekey", format!("x'{key_hex}'"))
        .map_err(|_| AppError::msg("Could not change the vault key"))?;
    conn.query_row("SELECT count(*) FROM sqlite_master", [], |r| r.get::<_, i64>(0))
        .map_err(|_| AppError::msg("Vault could not be reopened after changing the vault key"))?;
    Ok(())
}

fn migrate(conn: &Connection) -> AppResult<()> {
    conn.execute_batch(
        "
        CREATE TABLE IF NOT EXISTS items (
            id TEXT PRIMARY KEY,
            category TEXT NOT NULL,
            favorite INTEGER NOT NULL DEFAULT 0,
            created_at INTEGER NOT NULL,
            updated_at INTEGER NOT NULL,
            payload TEXT NOT NULL,
            deleted_at INTEGER
        );
        CREATE TABLE IF NOT EXISTS settings (
            key TEXT PRIMARY KEY,
            value TEXT NOT NULL
        );
        ",
    )?;
    let _ = conn.execute("ALTER TABLE items ADD COLUMN deleted_at INTEGER", []);
    Ok(())
}

pub fn upsert_item(conn: &Connection, item: &VaultItem) -> AppResult<()> {
    let payload = serde_json::to_string(&item.payload)?;
    conn.execute(
        "INSERT INTO items(id, category, favorite, created_at, updated_at, payload)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)
         ON CONFLICT(id) DO UPDATE SET
            category = excluded.category,
            favorite = excluded.favorite,
            updated_at = excluded.updated_at,
            payload = excluded.payload",
        params![
            item.id,
            item.category.as_str(),
            item.favorite as i64,
            item.created_at,
            item.updated_at,
            payload
        ],
    )?;
    Ok(())
}

pub fn delete_item(conn: &Connection, id: &str) -> AppResult<()> {
    delete_item_at(conn, id, crate::vault::now_secs())
}

pub fn delete_item_at(conn: &Connection, id: &str, now: i64) -> AppResult<()> {
    let n = conn.execute(
        "UPDATE items SET deleted_at = ?1 WHERE id = ?2 AND deleted_at IS NULL",
        params![now, id],
    )?;
    if n == 0 {
        return Err(AppError::NotFound);
    }
    Ok(())
}

pub fn restore_deleted_item(conn: &Connection, id: &str) -> AppResult<()> {
    let n = conn.execute(
        "UPDATE items SET deleted_at = NULL WHERE id = ?1 AND deleted_at IS NOT NULL",
        params![id],
    )?;
    if n == 0 {
        return Err(AppError::NotFound);
    }
    Ok(())
}

pub fn purge_expired_trash(conn: &Connection, now: i64) -> AppResult<usize> {
    let cutoff = now - 30 * 24 * 60 * 60;
    let n = conn.execute(
        "DELETE FROM items WHERE deleted_at IS NOT NULL AND deleted_at < ?1",
        params![cutoff],
    )?;
    Ok(n)
}

pub fn list_trash(conn: &Connection) -> AppResult<Vec<VaultItem>> {
    let mut stmt = conn.prepare(
        "SELECT id, category, favorite, created_at, updated_at, payload FROM items WHERE deleted_at IS NOT NULL",
    )?;
    let rows = stmt.query_map([], row_to_item)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

pub fn get_item(conn: &Connection, id: &str) -> AppResult<VaultItem> {
    conn.query_row(
        "SELECT id, category, favorite, created_at, updated_at, payload FROM items WHERE id = ?1 AND deleted_at IS NULL",
        params![id],
        row_to_item,
    )
    .optional()?
    .ok_or(AppError::NotFound)
}

pub fn list_items(conn: &Connection) -> AppResult<Vec<VaultItem>> {
    let mut stmt = conn.prepare(
        "SELECT id, category, favorite, created_at, updated_at, payload FROM items WHERE deleted_at IS NULL",
    )?;
    let rows = stmt.query_map([], row_to_item)?;
    let mut out = Vec::new();
    for row in rows {
        out.push(row?);
    }
    Ok(out)
}

fn row_to_item(r: &rusqlite::Row<'_>) -> rusqlite::Result<VaultItem> {
    let category_raw: String = r.get(1)?;
    let payload_raw: String = r.get(5)?;
    match serde_json::from_str::<ItemPayload>(&payload_raw) {
        Ok(payload) => Ok(VaultItem {
            id: r.get(0)?,
            category: Category::parse(&category_raw).unwrap_or(Category::Login),
            favorite: r.get::<_, i64>(2)? != 0,
            created_at: r.get(3)?,
            updated_at: r.get(4)?,
            payload,
            unreadable: false,
        }),
        Err(_) => Ok(VaultItem {
            id: r.get(0)?,
            category: Category::parse(&category_raw).unwrap_or(Category::Login),
            favorite: r.get::<_, i64>(2)? != 0,
            created_at: r.get(3)?,
            updated_at: r.get(4)?,
            payload: ItemPayload {
                title: "Unreadable item".into(),
                ..Default::default()
            },
            unreadable: true,
        }),
    }
}

pub fn load_settings(conn: &Connection) -> AppResult<AppSettings> {
    let mut settings = AppSettings::default();
    let mut stmt = conn.prepare("SELECT key, value FROM settings")?;
    let rows = stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?;
    for row in rows {
        let (key, value) = row?;
        match key.as_str() {
            "auto_lock_minutes" => settings.auto_lock_minutes = value.parse().unwrap_or(5),
            "clipboard_clear_seconds" => settings.clipboard_clear_seconds = value.parse().unwrap_or(30),
            "quick_search_shortcut" => settings.quick_search_shortcut = value,
            "hello_enabled" => settings.hello_enabled = value == "1" || value.eq_ignore_ascii_case("true"),
            "backup_keep" => settings.backup_keep = value.parse::<u32>().unwrap_or(14).max(14),
            "backup_primary_dir" => settings.backup_primary_dir = value,
            "backup_secondary_dir" => settings.backup_secondary_dir = value,
            "totp_enabled" => settings.totp_enabled = value == "1" || value.eq_ignore_ascii_case("true"),
            "last_secondary_backup_at" => settings.last_secondary_backup_at = value.parse().unwrap_or(0),
            "last_secondary_reminder_at" => settings.last_secondary_reminder_at = value.parse().unwrap_or(0),
            "pending_backup_verify" => settings.pending_backup_verify = value,
            _ => {}
        }
    }
    Ok(settings)
}

pub fn save_settings(conn: &Connection, settings: &AppSettings) -> AppResult<()> {
    let pairs = [
        ("auto_lock_minutes", settings.auto_lock_minutes.to_string()),
        ("clipboard_clear_seconds", settings.clipboard_clear_seconds.to_string()),
        ("quick_search_shortcut", settings.quick_search_shortcut.clone()),
        ("hello_enabled", if settings.hello_enabled { "1" } else { "0" }.into()),
        ("backup_keep", settings.backup_keep.to_string()),
        ("backup_primary_dir", settings.backup_primary_dir.clone()),
        ("backup_secondary_dir", settings.backup_secondary_dir.clone()),
        ("totp_enabled", if settings.totp_enabled { "1" } else { "0" }.into()),
        ("last_secondary_backup_at", settings.last_secondary_backup_at.to_string()),
        ("last_secondary_reminder_at", settings.last_secondary_reminder_at.to_string()),
        ("pending_backup_verify", settings.pending_backup_verify.clone()),
    ];
    for (key, value) in pairs {
        conn.execute(
            "INSERT INTO settings(key, value) VALUES (?1, ?2)
             ON CONFLICT(key) DO UPDATE SET value = excluded.value",
            params![key, value],
        )?;
    }
    Ok(())
}

pub fn checkpoint(conn: &Connection) -> AppResult<()> {
    conn.execute_batch("PRAGMA wal_checkpoint(TRUNCATE);")?;
    Ok(())
}

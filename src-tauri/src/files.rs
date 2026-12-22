//! Lists folders for Strongbox's own file chooser. Names only: it never opens a file.

use std::fs;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::error::{AppError, AppResult};

#[derive(Debug, Serialize)]
pub struct FolderEntry {
    pub name: String,
    pub path: String,
    pub is_folder: bool,
}

#[derive(Debug, Serialize)]
pub struct FolderView {
    pub path: String,
    pub parent: Option<String>,
    pub places: Vec<FolderEntry>,
    pub entries: Vec<FolderEntry>,
}

fn entry(name: impl Into<String>, path: &Path, is_folder: bool) -> FolderEntry {
    FolderEntry { name: name.into(), path: path.display().to_string(), is_folder }
}

/// Common folders, then every drive that is plugged in.
fn places() -> Vec<FolderEntry> {
    let known = [
        ("Desktop", dirs::desktop_dir()),
        ("Documents", dirs::document_dir()),
        ("Downloads", dirs::download_dir()),
    ];
    let mut out: Vec<FolderEntry> = known
        .into_iter()
        .filter_map(|(name, path)| path.filter(|p| p.is_dir()).map(|p| entry(name, &p, true)))
        .collect();
    for letter in 'C'..='Z' {
        let drive = PathBuf::from(format!("{letter}:\\"));
        if drive.is_dir() {
            out.push(entry(format!("Drive {letter}:"), &drive, true));
        }
    }
    out
}

fn is_hidden(name: &str, meta: &fs::Metadata) -> bool {
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        const HIDDEN_OR_SYSTEM: u32 = 0x2 | 0x4;
        if meta.file_attributes() & HIDDEN_OR_SYSTEM != 0 {
            return true;
        }
    }
    let _ = meta;
    name.starts_with('.') || name.starts_with('$')
}

/// Folders first, then files with one of `extensions`. No extensions means folders only.
pub fn list_folder(path: Option<&str>, extensions: &[String]) -> AppResult<FolderView> {
    let folder = match path.filter(|p| !p.trim().is_empty()) {
        Some(path) => PathBuf::from(path),
        None => dirs::download_dir()
            .filter(|p| p.is_dir())
            .or_else(dirs::home_dir)
            .ok_or_else(|| AppError::msg("Could not find a folder to start in."))?,
    };
    let listing = fs::read_dir(&folder).map_err(|e| AppError::msg(format!("This folder could not be opened: {e}")))?;
    let mut entries: Vec<FolderEntry> = listing
        .filter_map(Result::ok)
        .filter_map(|item| {
            let name = item.file_name().to_string_lossy().into_owned();
            let meta = item.metadata().ok()?;
            if is_hidden(&name, &meta) {
                return None;
            }
            let path = item.path();
            let wanted = meta.is_dir()
                || path
                    .extension()
                    .and_then(|ext| ext.to_str())
                    .is_some_and(|ext| extensions.iter().any(|want| want.eq_ignore_ascii_case(ext)));
            wanted.then(|| entry(name, &path, meta.is_dir()))
        })
        .collect();
    entries.sort_by_key(|e| (!e.is_folder, e.name.to_lowercase()));
    Ok(FolderView {
        parent: folder.parent().map(|p| p.display().to_string()),
        path: folder.display().to_string(),
        places: places(),
        entries,
    })
}

/// Used before saving, because the list above leaves out hidden files.
pub fn path_kind(path: &Path) -> &'static str {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.is_dir() => "folder",
        Ok(_) => "file",
        Err(_) => "none",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_folders_first_and_only_the_wanted_files() {
        let dir = tempfile::tempdir().unwrap();
        fs::create_dir(dir.path().join("zoo")).unwrap();
        for name in ["b.CSV", "a.csv", "secret.txt", ".hidden.csv"] {
            fs::write(dir.path().join(name), "made up").unwrap();
        }
        let path = dir.path().display().to_string();
        let names = |ext: &[String]| -> Vec<String> {
            list_folder(Some(&path), ext).unwrap().entries.into_iter().map(|e| e.name).collect()
        };
        assert_eq!(names(&["csv".into()]), ["zoo", "a.csv", "b.CSV"]);
        assert_eq!(names(&[]), ["zoo"], "a folder chooser shows no files");
        assert_eq!(path_kind(&dir.path().join(".hidden.csv")), "file", "a hidden file still counts when saving");
        assert_eq!(path_kind(&dir.path().join("zoo")), "folder");
        assert_eq!(path_kind(&dir.path().join("new.csv")), "none");
        assert!(list_folder(Some(&dir.path().join("missing").display().to_string()), &[]).is_err());
    }
}

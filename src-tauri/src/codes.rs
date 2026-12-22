//! Backup codes: one per line, with "used " in front of the ones already spent.
use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

use parking_lot::Mutex;
use serde::Serialize;

use crate::error::{AppError, AppResult};

const USED: &str = "used ";
const MAX_FILE: u64 = 256 * 1024;

/// How many codes are still good.
pub fn left(codes: &str) -> usize {
    codes.lines().filter(|l| !l.trim().is_empty() && !l.trim().starts_with(USED)).count()
}

#[derive(Debug, Serialize)]
pub struct CodesFile {
    pub codes: Vec<String>,
    /// The file name and the words around the codes, to work out which account they are for.
    pub about: String,
}

/// The last file read here, and so the only one that may be deleted afterwards.
static LAST: Mutex<Option<PathBuf>> = Mutex::new(None);

pub fn read_file(path: &Path) -> AppResult<CodesFile> {
    if fs::metadata(path)?.len() > MAX_FILE {
        return Err(AppError::msg("That file is too big to be a list of backup codes."));
    }
    let bytes = fs::read(path)?;
    // Windows Notepad and some sites write UTF-16.
    let text = match bytes.as_slice() {
        [0xff, 0xfe, rest @ ..] => String::from_utf16_lossy(&rest.chunks_exact(2).map(|b| u16::from_le_bytes([b[0], b[1]])).collect::<Vec<_>>()),
        _ => String::from_utf8_lossy(&bytes).into_owned(),
    };
    let (codes, words) = find(&text);
    if codes.is_empty() {
        return Err(AppError::msg("No backup codes were found in that file. You can still paste them in by hand."));
    }
    *LAST.lock() = Some(path.to_path_buf());
    let name = path.file_stem().unwrap_or_default().to_string_lossy();
    Ok(CodesFile { codes, about: format!("{name} {words}") })
}

/// Deletes the downloaded file once its codes are saved.
pub fn delete_file(path: &Path) -> AppResult<()> {
    let mut last = LAST.lock();
    if last.as_deref() != Some(path) {
        return Err(AppError::msg("Only the file that was just imported can be deleted here."));
    }
    fs::remove_file(path)?;
    *last = None;
    Ok(())
}

/// The outline of a possible code: "a1b2-c3d4" is "xxxx-xxxx". None when it can't be one.
fn shape(cell: &str) -> Option<String> {
    let size = cell.chars().filter(char::is_ascii_alphanumeric).count();
    // Spaces only split numbers, as in "1234 5678". Between letters they split words.
    let spaced = cell.contains(' ');
    let fits = (5..=64).contains(&size)
        && cell.starts_with(|c: char| c.is_ascii_alphanumeric())
        && cell.ends_with(|c: char| c.is_ascii_alphanumeric())
        && cell.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || (c == ' ' && spaced))
        && (!spaced || cell.chars().all(|c| c.is_ascii_digit() || c == ' '));
    fits.then(|| cell.chars().map(|c| if c.is_ascii_alphanumeric() { 'x' } else { c }).collect())
}

/// Takes "3. ", "3) ", "- " or "* " off the front.
fn without_number(cell: &str) -> &str {
    let cell = cell.trim().trim_start_matches(['*', '-', '\u{2022}', '[', ']', '"', '\'']).trim_start();
    let digits = cell.len() - cell.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let rest = &cell[digits..];
    let cell = if (1..=2).contains(&digits) && rest.starts_with(['.', ')', ':']) { rest[1..].trim_start() } else { cell };
    cell.trim_end_matches(['"', '\'', '.', ']']).trim_end()
}

/// Finds the codes: the largest set of pieces that look alike. Returns them with the other words.
fn find(text: &str) -> (Vec<String>, String) {
    let mut cells: Vec<(String, String)> = Vec::new();
    let mut words = String::new();
    for line in text.lines() {
        // Sites put codes in columns, with tabs, commas or a few spaces between.
        let line = line.replace(['\t', ',', ';', '|'], "  ");
        let parts: Vec<&str> = line.split("  ").map(without_number).filter(|c| !c.is_empty()).collect();
        let shapes: Vec<_> = parts.iter().map(|c| shape(c)).collect();
        for (cell, shape) in parts.iter().zip(shapes) {
            match shape {
                Some(shape) => cells.push((cell.to_string(), shape)),
                None if words.len() < 600 => { words.push_str(cell); words.push(' '); }
                None => {}
            }
        }
        // Some files have one line such as "Codes: ab12-cd34 ef56-gh78".
        if parts.len() == 1 && shape(parts[0]).is_none() {
            for cell in parts[0].split_whitespace().map(without_number) {
                if cell.contains(|c: char| c.is_ascii_digit()) && !cell.contains(' ') {
                    if let Some(shape) = shape(cell) {
                        cells.push((cell.to_string(), shape));
                    }
                }
            }
        }
    }
    // Only a real code has a digit or capitals in it, so words that happen to fit don't choose the outline.
    let codelike = |c: &str| c.contains(|c: char| c.is_ascii_digit()) || !c.contains(|c: char| c.is_ascii_lowercase());
    let mut count: HashMap<&str, usize> = HashMap::new();
    for (_, shape) in cells.iter().filter(|(c, _)| codelike(c)) {
        *count.entry(shape).or_default() += 1;
    }
    let Some(best) = count.into_iter().max_by_key(|(shape, n)| (*n, shape.len())).map(|(shape, _)| shape.to_string()) else {
        return (Vec::new(), words);
    };
    let mut codes: Vec<String> = Vec::new();
    for (cell, shape) in cells {
        if shape == best && !codes.contains(&cell) {
            codes.push(cell);
        } else if words.len() < 600 {
            words.push_str(&cell);
            words.push(' ');
        }
    }
    (codes, words)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_codes_in_the_files_sites_give() {
        let google = "SAVE YOUR BACKUP CODES\nKeep these backup codes somewhere safe but accessible.\n\n1. 1234 5678\t\t 6. 2345 6789\n2. 3456 7890\t\t 7. 4567 8901\n3. 5678 9012\t\t 8. 6789 0123\n\n(ada@example.com)\n\n* You can only use each backup code once.\n* These codes were generated on: Dec 22, 2026.\n";
        let (codes, words) = find(google);
        assert_eq!(codes, ["1234 5678", "2345 6789", "3456 7890", "4567 8901", "5678 9012", "6789 0123"]);
        assert!(words.contains("ada@example.com"));

        assert_eq!(find("a1b2c-3d4e5\r\nf6a7b-8c9d0\r\nabcde-fabcd\r\n").0.len(), 3, "GitHub, and one code without a digit");
        assert_eq!(find("These are your Discord backup codes for ada!\n\n* abcd-1234\n* efgh-5678\n").0, ["abcd-1234", "efgh-5678"]);
        assert_eq!(find("Epic Games backup codes\nR5QX2\nT7WK9\nHJ3PL\n").0, ["R5QX2", "T7WK9", "HJ3PL"]);
        assert_eq!(find("123456, 234567, 345678\n456789, 567890, 678901").0.len(), 6);
        assert_eq!(find("Your recovery code: K9FJ-22LM-81QZ-77AB").0, ["K9FJ-22LM-81QZ-77AB"]);
        assert_eq!(find("[\"11112222\",\"33334444\"]").0, ["11112222", "33334444"]);
        assert!(find("Dear Ada, thank you for signing up with us. Regards").0.is_empty());
    }

    #[test]
    fn used_codes_are_not_counted_and_only_the_imported_file_can_be_deleted() {
        assert_eq!(left("aaaa-1111\nused bbbb-2222\n\ncccc-3333"), 2);
        let dir = tempfile::tempdir().unwrap();
        let (file, other) = (dir.path().join("cloudflare codes.txt"), dir.path().join("other.txt"));
        fs::write(&file, "aaaa-1111\nbbbb-2222").unwrap();
        fs::write(&other, "keep me").unwrap();
        let read = read_file(&file).unwrap();
        assert_eq!(read.codes.len(), 2);
        assert!(read.about.contains("cloudflare"));
        assert!(delete_file(&other).is_err() && other.exists());
        delete_file(&file).unwrap();
        assert!(!file.exists());
        assert!(read_file(&other).is_err(), "no codes in it");
    }
}

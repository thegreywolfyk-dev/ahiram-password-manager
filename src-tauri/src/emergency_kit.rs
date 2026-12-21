use std::fs;
use std::path::Path;

use crate::error::AppResult;

/// Minimal PDF writer for a printable Emergency Kit. No custom crypto; this is layout only.
pub fn write_emergency_kit_pdf(
    path: &Path,
    vault_id: &str,
    secret_key: &str,
    created_at: &str,
    data_dir: &str,
) -> AppResult<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }
    let lines = vec![
        "STRONGBOX EMERGENCY KIT".to_string(),
        "For Strongbox on Windows 10 and Windows 11".into(),
        "".into(),
        "PRINT THIS PAGE and store it securely offline.".into(),
        "Do not keep this kit in the same folder as the vault.".into(),
        "Do not upload this kit to a cloud drive, email, or chat.".into(),
        "".into(),
        "If you lose BOTH the Master Password and this Secret Key,".into(),
        "the vault is permanently unrecoverable. Strongbox cannot reset it.".into(),
        "".into(),
        "Anyone with this Secret Key AND your Master Password can open the vault.".into(),
        "".into(),
        format!("Vault ID: {vault_id}"),
        format!("Created: {created_at}"),
        format!("Vault folder: {data_dir}"),
        "".into(),
        "SECRET KEY".into(),
        secret_key.to_string(),
        "".into(),
        "MASTER PASSWORD HINT (write by hand; do not write the password itself)".into(),
        "________________________________________________________________".into(),
        "________________________________________________________________".into(),
        "".into(),
        "HOW TO RESTORE".into(),
        "1. Install Strongbox on Windows 10 or Windows 11.".into(),
        "2. Restore a backup, or open the vault on a new PC.".into(),
        "3. Enter the Secret Key exactly as printed above.".into(),
        "4. Enter your Master Password.".into(),
        "".into(),
        "On this PC, Strongbox protects the Secret Key with Windows DPAPI.".into(),
        "A new PC cannot reuse that protection; use this printed kit instead.".into(),
        "".into(),
        "Strongbox never uploads this kit. v1 is fully offline.".into(),
    ];
    fs::write(path, render_pdf(&lines))?;
    Ok(())
}

pub fn write_emergency_kit_html(path: &Path, vault_id: &str, secret_key: &str, created_at: &str) -> AppResult<()> {
    let html = format!(
        r#"<!doctype html>
<html><head><meta charset="utf-8"><title>Strongbox Emergency Kit</title>
<style>
body {{ font-family: Segoe UI, sans-serif; max-width: 720px; margin: 40px auto; color: #1b2430; }}
h1 {{ letter-spacing: 0.08em; }}
.key {{ font-size: 22px; font-family: Consolas, monospace; padding: 16px; border: 2px solid #0f4c81; }}
.hint {{ margin-top: 32px; border-bottom: 1px solid #333; height: 36px; }}
</style></head>
<body>
<h1>Strongbox Emergency Kit</h1>
<p>For Strongbox on Windows 10 and Windows 11. Print this page and store it securely offline.</p>
<p><strong>If you lose both the Master Password and this Secret Key, the vault is permanently unrecoverable.</strong> Strongbox cannot reset or recover it.</p>
<p>Do not store this kit in the same folder as the vault, and do not upload it to a cloud drive, email, or chat.</p>
<p>The Secret Key plus your Master Password unlock the vault. On this PC the Secret Key is protected with Windows DPAPI; a new PC needs this printed kit.</p>
<p><strong>Vault ID:</strong> {vault_id}<br><strong>Created:</strong> {created_at}</p>
<h2>Secret Key</h2>
<div class="key">{secret_key}</div>
<h2>Master Password hint</h2>
<p>Write a hint by hand. Do not write the Master Password itself.</p>
<div class="hint"></div>
<div class="hint"></div>
</body></html>"#
    );
    fs::write(path, html)?;
    Ok(())
}

fn render_pdf(lines: &[String]) -> Vec<u8> {
    let mut content = String::from("BT\n/F1 12 Tf\n50 760 Td\n14 TL\n");
    for (i, line) in lines.iter().enumerate() {
        let escaped = escape_pdf(line);
        if i == 0 {
            content.push_str("/F1 18 Tf\n");
            content.push_str(&format!("({escaped}) Tj\nT*\n/F1 12 Tf\n"));
        } else if line == "SECRET KEY" {
            content.push_str("/F1 14 Tf\n");
            content.push_str(&format!("({escaped}) Tj\nT*\n/F1 12 Tf\n"));
        } else {
            content.push_str(&format!("({escaped}) Tj\nT*\n"));
        }
    }
    content.push_str("ET\n");
    let stream = content.into_bytes();

    let mut objects: Vec<Vec<u8>> = Vec::new();
    objects.push(b"<< /Type /Catalog /Pages 2 0 R >>".to_vec());
    objects.push(b"<< /Type /Pages /Kids [3 0 R] /Count 1 >>".to_vec());
    objects.push(b"<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Contents 4 0 R /Resources << /Font << /F1 5 0 R >> >> >>".to_vec());
    let mut contents_obj = format!("<< /Length {} >>\nstream\n", stream.len()).into_bytes();
    contents_obj.extend_from_slice(&stream);
    contents_obj.extend_from_slice(b"\nendstream");
    objects.push(contents_obj);
    objects.push(b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>".to_vec());

    let mut pdf = b"%PDF-1.4\n".to_vec();
    let mut offsets = vec![0usize];
    for (i, obj) in objects.iter().enumerate() {
        offsets.push(pdf.len());
        pdf.extend_from_slice(format!("{} 0 obj\n", i + 1).as_bytes());
        pdf.extend_from_slice(obj);
        pdf.extend_from_slice(b"\nendobj\n");
    }
    let xref = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n", objects.len() + 1).as_bytes());
    pdf.extend_from_slice(b"0000000000 65535 f \n");
    for off in offsets.iter().skip(1) {
        pdf.extend_from_slice(format!("{off:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref}\n%%EOF\n",
            objects.len() + 1
        )
        .as_bytes(),
    );
    pdf
}

fn escape_pdf(input: &str) -> String {
    input
        .chars()
        .map(|c| match c {
            '\\' => "\\\\".into(),
            '(' => "\\(".into(),
            ')' => "\\)".into(),
            c if c.is_ascii() => c.to_string(),
            _ => "?".into(),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pdf_contains_secret_key_and_header() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("kit.pdf");
        write_emergency_kit_pdf(&path, "A3-TESTID", "A3-TESTID-SECRET-KEY-VALUE-HERE12", "2026-12-21", "C:/vault").unwrap();
        let bytes = fs::read(&path).unwrap();
        let text = String::from_utf8_lossy(&bytes);
        assert!(text.starts_with("%PDF-1.4"));
        assert!(text.contains("A3-TESTID-SECRET-KEY-VALUE-HERE12"));
        assert!(text.contains("STRONGBOX EMERGENCY KIT"));
        assert!(text.contains("permanently unrecoverable"));
        assert!(text.contains("same folder as the vault"));
        assert!(text.contains("PRINT THIS PAGE"));
    }
}

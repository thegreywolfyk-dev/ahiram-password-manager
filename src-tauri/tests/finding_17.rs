//! Finding 17: Emergency Kit can be viewed again after Master Password re-entry,
//! saves one PDF to a chosen path, warns on cloud folders, and can be deleted.
//! Made-up passwords and Secret Keys only.

use std::fs;
use std::path::Path;

use strongbox_lib::paths::cloud_sync_warning;
use strongbox_lib::vault::VaultService;

#[test]
fn finding_17_emergency_kit_requires_reauth_saves_one_pdf_warns_and_deletes() {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    let created = vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();

    assert!(
        vault.view_emergency_kit("Wrong-Password-TEST").is_err(),
        "viewing the Emergency Kit must require the Master Password"
    );
    let viewed = vault
        .view_emergency_kit("Copper-Meadow-Lantern-91-TEST")
        .expect("re-entering the Master Password must reveal the kit");
    assert_eq!(viewed.secret_key, created.secret_key);
    assert_eq!(viewed.vault_id, created.vault_id);

    let chosen_dir = tempfile::tempdir().unwrap();
    let chosen = chosen_dir.path().join("chosen-emergency-kit.pdf");
    assert!(
        vault
            .save_emergency_kit(&chosen, None, Some("Wrong-Password-TEST"))
            .is_err(),
        "saving the kit from Settings must require the Master Password"
    );

    let saved = vault
        .save_emergency_kit(&chosen, None, Some("Copper-Meadow-Lantern-91-TEST"))
        .unwrap();
    assert_eq!(Path::new(&saved.path), chosen.as_path());
    assert!(chosen.exists());
    let siblings: Vec<_> = fs::read_dir(chosen_dir.path())
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    assert_eq!(siblings, vec!["chosen-emergency-kit.pdf".to_string()]);
    let pdf = fs::read(&chosen).unwrap();
    assert!(pdf.starts_with(b"%PDF-1.4"));
    assert!(!chosen_dir.path().join("chosen-emergency-kit.html").exists());

    let cloud = chosen_dir.path().join("OneDrive").join("kit.pdf");
    let warning = vault
        .emergency_kit_cloud_warning(&cloud)
        .expect("cloud-synced folders must produce a warning");
    assert!(warning.to_lowercase().contains("onedrive") || warning.to_lowercase().contains("cloud"));
    assert!(cloud_sync_warning(Path::new(r"C:\Users\Ada\Dropbox\kit.pdf")).is_some());
    assert!(cloud_sync_warning(Path::new(r"C:\Users\Ada\Google Drive\kit.pdf")).is_some());

    vault.delete_emergency_kit_files().unwrap();
    assert!(!chosen.exists(), "delete must remove the saved Emergency Kit file");
}

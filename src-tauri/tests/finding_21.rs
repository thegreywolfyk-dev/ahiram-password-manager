//! Finding 21: CSV import must keep leading and trailing spaces in passwords,
//! notes, and TOTP keys.
//! Made-up secrets only.

use ahiram_lib::import::parse_csv;
use ahiram_lib::vault::VaultService;

#[test]
fn finding_21_csv_import_preserves_secret_whitespace() {
    let csv = "name,url,username,password,note\n\
Space Login,https://space.example/login,space-user,  Made-up-Space-Password-21!  ,  made-up spaced note  \n";
    let parsed = parse_csv(csv, 1).unwrap();
    assert_eq!(parsed.items.len(), 1);
    assert_eq!(parsed.items[0].payload.password, "  Made-up-Space-Password-21!  ");
    assert_eq!(parsed.items[0].payload.notes, "  made-up spaced note  ");

    let totp_csv = "title,username,password,notes,otpauth\n\
Totp Login,totp-user,  totp-pass-21  ,  totp note  ,  otpauth://totp/Demo:totp-user?secret=JBSWY3DPEHPK3PXP  \n";
    let totp_parsed = parse_csv(totp_csv, 1).unwrap();
    assert_eq!(totp_parsed.items[0].payload.password, "  totp-pass-21  ");
    assert_eq!(totp_parsed.items[0].payload.notes, "  totp note  ");
    assert_eq!(
        totp_parsed.items[0].payload.totp,
        "  otpauth://totp/Demo:totp-user?secret=JBSWY3DPEHPK3PXP  "
    );

    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    vault.create_vault("Copper-Meadow-Lantern-91-TEST").unwrap();
    let preview = vault.preview_import(csv, None).unwrap();
    vault
        .commit_import(&preview.import_id, ahiram_lib::models::DuplicatePolicy::Skip)
        .unwrap();
    let items = vault.list_items(Some("space-user"), None, None, false).unwrap();
    assert_eq!(items.len(), 1);
    let item = vault.get_item(&items[0].id).unwrap();
    assert_eq!(item.payload.password, "  Made-up-Space-Password-21!  ");
    assert_eq!(item.payload.notes, "  made-up spaced note  ");

    let ahiram_csv = "id,category,favorite,created_at,updated_at,title,username,password,url,notes,totp,tags,cardholder,card_number,card_expiry,card_cvv,card_pin,api_key,api_secret,license_key\n\
,login,false,1,1,Ahiram Space,sb-user,  sb-pass-21  ,https://sb.example,  sb note  ,  JBSWY3DPEHPK3PXP  ,,, ,,, ,,,\n";
    let ahiram = parse_csv(ahiram_csv, 1).unwrap();
    assert_eq!(ahiram.items[0].payload.password, "  sb-pass-21  ");
    assert_eq!(ahiram.items[0].payload.notes, "  sb note  ");
    assert_eq!(ahiram.items[0].payload.totp, "  JBSWY3DPEHPK3PXP  ");
}

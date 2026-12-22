//! The link to the Chrome extension: who may use it, and which logins it gives. Made-up data only.
use std::sync::Arc;

use parking_lot::Mutex;
use serde_json::{json, Value};
use strongbox_lib::browser::Browser;
use strongbox_lib::models::{Category, ItemPayload, VaultItem};
use strongbox_lib::vault::{SharedVault, VaultService};

const MASTER: &str = "Copper-Meadow-Lantern-91-TEST";

fn login(title: &str, url: &str, username: &str, password: &str) -> VaultItem {
    VaultItem {
        id: String::new(),
        category: Category::Login,
        favorite: false,
        created_at: 0,
        updated_at: 0,
        unreadable: false,
        payload: ItemPayload { title: title.into(), url: url.into(), username: username.into(), password: password.into(), ..Default::default() },
    }
}

fn setup() -> (tempfile::TempDir, Arc<SharedVault>, Browser) {
    let dir = tempfile::tempdir().unwrap();
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    vault.create_vault(MASTER).unwrap();
    vault.save_item(login("Example", "https://accounts.example.com/signin", "ada", "Made-up-One-1!")).unwrap();
    vault.save_item(login("Other", "https://other.test", "ada", "Made-up-Two-2!")).unwrap();
    let vault = Arc::new(Mutex::new(vault));
    let browser = Browser::new(vault.clone(), || ());
    (dir, vault, browser)
}

fn send(browser: &Browser, message: Value) -> Value {
    serde_json::from_slice(&browser.handle(&serde_json::to_vec(&message).unwrap())).unwrap()
}

fn connect(browser: &Browser) -> String {
    let code = browser.start_pairing().unwrap();
    send(browser, json!({ "cmd": "pair", "code": code }))["token"].as_str().unwrap().to_string()
}

#[test]
fn only_a_browser_that_was_given_the_code_gets_anything() {
    let (_dir, vault, browser) = setup();
    let page = "https://console.example.com";
    assert_eq!(send(&browser, json!({ "id": 7, "cmd": "list", "url": page }))["error"], "not_paired");
    assert_eq!(send(&browser, json!({ "id": 7, "cmd": "list", "url": page }))["id"], 7);
    assert!(send(&browser, json!({ "cmd": "pair", "code": "" }))["token"].is_null(), "no code was asked for yet");

    let code = browser.start_pairing().unwrap();
    for _ in 0..5 {
        assert!(send(&browser, json!({ "cmd": "pair", "code": "WRONG-222" }))["token"].is_null());
    }
    assert!(send(&browser, json!({ "cmd": "pair", "code": code }))["token"].is_null(), "five wrong tries end that code");

    let code = browser.start_pairing().unwrap();
    let token = send(&browser, json!({ "cmd": "pair", "code": code.to_lowercase() }))["token"].as_str().unwrap().to_string();
    assert!(send(&browser, json!({ "cmd": "pair", "code": code }))["token"].is_null(), "a code works once");
    assert_eq!(send(&browser, json!({ "cmd": "list", "url": page, "token": token }))["items"][0]["username"], "ada");
    assert_eq!(send(&browser, json!({ "cmd": "list", "url": page, "token": "guess" }))["error"], "not_paired");

    vault.lock().lock();
    for cmd in ["status", "list", "fill", "generate", "check", "save", "pair"] {
        assert_eq!(send(&browser, json!({ "cmd": cmd, "url": page, "token": token }))["error"], "locked", "{cmd}");
    }
    vault.lock().unlock(MASTER, None).unwrap();
    assert!(send(&browser, json!({ "cmd": "status", "token": token }))["error"].is_null(), "stays connected after a lock");
    browser.disconnect().unwrap();
    assert_eq!(send(&browser, json!({ "cmd": "status", "token": token }))["error"], "not_paired");
    for bad in [&b""[..], b"not json", b"[]", b"{\"cmd\":5}"] {
        browser.handle(bad); // must not panic
    }
}

#[test]
fn a_password_goes_only_to_its_own_site() {
    let (_dir, _vault, browser) = setup();
    let token = connect(&browser);
    let list = send(&browser, json!({ "cmd": "list", "url": "https://console.example.com", "token": token }));
    assert_eq!(list["items"].as_array().unwrap().len(), 1);
    assert!(!list.to_string().contains("Made-up"), "the list never holds a password");
    let id = list["items"][0]["id"].clone();
    let fill = |url: &str| send(&browser, json!({ "cmd": "fill", "item": id, "url": url, "token": token }));
    assert_eq!(fill("https://console.example.com")["password"], "Made-up-One-1!");
    for url in ["https://other.test", "https://example.com.evil.net", "http://accounts.example.com", ""] {
        assert!(fill(url)["password"].is_null(), "{url}");
    }
}

#[test]
fn cards_can_be_used_but_notes_api_keys_and_backup_codes_never() {
    let (_dir, vault, browser) = setup();
    let token = connect(&browser);
    let add = |category: Category, payload: ItemPayload| {
        let item = VaultItem { id: String::new(), category, favorite: false, created_at: 0, updated_at: 0, unreadable: false, payload };
        vault.lock().save_item(item).unwrap().id
    };
    let url = "https://pay.example.com";
    let card = add(Category::Card, ItemPayload { title: "Spare card".into(), cardholder: "Ada L".into(), card_number: "4242 4242 4242 4242".into(), card_expiry: "09/29".into(), card_cvv: "123".into(), card_pin: "9876".into(), url: url.into(), ..Default::default() });
    let note = add(Category::Note, ItemPayload { title: "Private note".into(), notes: "SECRET-NOTE".into(), password: "SECRET-PW".into(), url: url.into(), ..Default::default() });
    let key = add(Category::ApiKey, ItemPayload { title: "Cloud key".into(), api_key: "SECRET-KEY".into(), password: "SECRET-PW".into(), url: url.into(), ..Default::default() });

    let list = send(&browser, json!({ "cmd": "cards", "url": url, "token": token }));
    assert_eq!(list["items"], json!([{ "id": card, "title": "Spare card", "ends": "4242" }]));
    let fill = |item: &str, url: &str| send(&browser, json!({ "cmd": "fill_card", "item": item, "url": url, "token": token }));
    let filled = fill(&card, url);
    assert_eq!((&filled["code"], &filled["expiry"]), (&json!("123"), &json!("09/29")));
    assert!(!filled.to_string().contains("9876"), "the PIN is never given out");
    assert!(!fill(&card, "http://pay.example.com")["error"].is_null(), "not on a page without encryption");

    let codes = add(Category::Codes, ItemPayload { title: "Spare codes".into(), codes: "SECRET-1111\nused SECRET-2222\nSECRET-3333".into(), username: "ada".into(), password: "SECRET-PW".into(), url: url.into(), ..Default::default() });
    assert_eq!(vault.lock().list_items(None, Some("codes"), None, false).unwrap()[0].subtitle, "ada · 2 left");

    for id in [&note, &key, &codes] {
        for cmd in ["status", "list", "cards", "fill", "fill_card", "check", "save", "generate"] {
            let reply = send(&browser, json!({ "cmd": cmd, "item": id, "url": url, "username": "x", "password": "y", "token": token })).to_string();
            assert!(!reply.contains("SECRET") && !reply.contains("Private note") && !reply.contains("Cloud key") && !reply.contains("Spare codes"), "{cmd}: {reply}");
        }
    }
    assert_eq!(vault.lock().reveal_secret(&note, "password").unwrap(), "SECRET-PW", "and they can't be changed");
}

#[test]
fn typed_logins_are_saved_and_an_old_password_is_kept() {
    let (_dir, vault, browser) = setup();
    let token = connect(&browser);
    let site = "https://www.example.com";
    let ask = |cmd: &str, username: &str, password: &str, item: &Value| {
        send(&browser, json!({ "cmd": cmd, "url": site, "username": username, "password": password, "item": item, "token": token }))
    };
    assert_eq!(ask("check", "ADA", "Made-up-One-1!", &json!(""))["kind"], "same");
    assert_eq!(ask("check", "grace", "Made-up-One-1!", &json!(""))["kind"], "new");
    assert_eq!(ask("check", "", "Changed-3!", &json!(""))["kind"], "choose", "never guess whose password changed");
    let update = ask("check", "ada", "Changed-3!", &json!(""));
    assert_eq!(update["kind"], "update");
    assert!(!update.to_string().contains("Made-up"));

    assert_eq!(ask("save", "ada", "Changed-3!", &update["item"])["saved"], true);
    let id = update["item"].as_str().unwrap();
    assert_eq!(vault.lock().reveal_secret(id, "password").unwrap(), "Changed-3!");
    assert_eq!(vault.lock().reveal_secret(id, "previous_password").unwrap(), "Made-up-One-1!");

    assert!(!ask("save", "grace", "Hers-9!", &update["item"])["error"].is_null(), "one account's password never replaces another's");
    assert_eq!(vault.lock().reveal_secret(id, "password").unwrap(), "Changed-3!");

    assert_eq!(ask("save", "grace", "Brand-new-4!", &json!(""))["saved"], true);
    assert_eq!(vault.lock().list_items(Some("grace"), None, None, false).unwrap()[0].title, "example.com");
    let other = vault.lock().list_items(Some("other.test"), None, None, false).unwrap()[0].id.clone();
    assert!(!ask("save", "ada", "Stolen-5!", &json!(other))["error"].is_null(), "one site can't change another site's login");
    assert!(!ask("save", "x", "", &json!(""))["error"].is_null());
}

#[test]
fn logins_can_be_put_in_a_group_and_taken_out_again() {
    let (_dir, vault, _browser) = setup();
    let mut vault = vault.lock();
    let before = vault.list_items(None, None, None, false).unwrap();
    let ids: Vec<String> = before.iter().map(|i| i.id.clone()).collect();
    vault.set_group(&ids, "  My things ").unwrap();
    let after = vault.list_items(None, None, None, false).unwrap();
    assert!(after.iter().all(|i| i.group == "My things"));
    assert!(after.iter().all(|i| before.iter().any(|b| b.id == i.id && b.updated_at == i.updated_at)), "grouping is not an edit");
    assert_eq!(vault.reveal_secret(&ids[0], "username").unwrap(), "ada", "nothing else changes");

    let broken = [ids[0].clone(), "no-such-item".into()];
    assert!(vault.set_group(&broken, "Half").is_err());
    assert!(vault.set_group(&ids, &"x".repeat(41)).is_err());
    assert!(vault.list_items(None, None, None, false).unwrap().iter().all(|i| i.group == "My things"), "a failed change changes nothing");
    vault.set_group(&ids[..1], "").unwrap();
    assert_eq!(vault.list_items(None, None, None, false).unwrap().iter().filter(|i| i.group.is_empty()).count(), 1);
}

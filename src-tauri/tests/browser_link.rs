//! The link to the Chrome extension: who may use it, and which logins it gives. Made-up data only.
use std::sync::Arc;

use parking_lot::Mutex;
use serde_json::{json, Value};
use ahiram_lib::browser::Browser;
use ahiram_lib::models::{Category, ItemPayload, VaultItem};
use ahiram_lib::vault::{SharedVault, VaultService};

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
    let browser = Browser::new(vault.clone(), |_| ());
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

#[test]
fn assistant_can_ask_but_only_the_person_can_allow() {
    let (_dir, vault, browser) = setup();
    let assistant = |op: &str, more: Value| {
        let mut message = json!({ "cmd": "assistant", "op": op });
        message.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
        send(&browser, message)
    };
    let start = |site: &str| assistant("start", json!({ "kind": "login", "site": site, "note": "to check the billing page" }));
    assert!(!start("example.com")["error"].is_null(), "off until the person turns it on");
    vault.lock().set_value("assistant_login", Some("1")).unwrap();
    assert!(!start("example.com")["error"].is_null(), "and Chrome must be connected");
    let token = connect(&browser);
    for bad in ["", "com", "file:///C:/x", "http://example.com", "not a site"] {
        assert!(!start(bad)["error"].is_null(), "{bad}");
    }
    let page = |tab: i64, url: &str, password: bool| {
        send(&browser, json!({ "cmd": "job", "kind": "login", "tab": tab, "url": url, "host": "x", "password": password, "token": token }))
    };
    let state = |job: &Value| assistant("wait", json!({ "job": job }))["state"].as_str().unwrap().to_string();

    let job = start("example.com")["job"].clone();
    assert_eq!(start("example.com")["job"], job, "asking twice is one request");
    assert!(!start("other.test")["error"].is_null(), "one request at a time");
    page(1, "https://example.com.evil.net", true);
    page(1, "https://other.test", true);
    assert_eq!(state(&job), "looking", "another site doesn't count");
    let own = "https://accounts.example.com";
    assert_eq!(page(3, own, true), json!({ "id": null, "asked": true }), "nothing before an answer");
    assert_eq!(state(&job), "asking");

    let asked = serde_json::to_value(browser.desk.request(&vault.lock()).unwrap()).unwrap();
    assert_eq!((&asked["page"], &asked["note"]), (&json!("accounts.example.com"), &json!("to check the billing page")));
    let choice = asked["choices"][0]["id"].as_str().unwrap().to_string();
    let other = vault.lock().list_items(Some("other.test"), None, None, false).unwrap()[0].id.clone();
    let id = asked["id"].as_u64().unwrap();
    assert!(browser.desk.answer(&mut vault.lock(), id, Some(&other), None).is_err(), "not a login of another site");
    assert!(browser.desk.answer(&mut vault.lock(), id + 1, Some(&choice), None).is_err());
    browser.desk.answer(&mut vault.lock(), id, Some(&choice), None).unwrap();

    assert!(page(4, own, true)["login"].is_null(), "only the tab the person was shown");
    assert!(!page(3, "https://other.test", true).to_string().contains("Made-up"), "and only that site");
    assert_eq!(page(3, own, false)["login"], json!({ "username": "ada" }), "first page of two");
    assert!(page(3, own, false)["login"].is_null(), "once");
    assert_eq!(page(3, "https://login.example.com", true)["login"]["password"], "Made-up-One-1!");
    assert!(page(3, own, true)["login"].is_null(), "a yes works once");
    let told = assistant("wait", json!({ "job": job }));
    assert_eq!(told, json!({ "id": null, "state": "done", "page": "accounts.example.com" }), "The assistant hears only that it is done");
    assert_eq!(state(&job), "gone");

    let job = start("example.com")["job"].clone();
    page(3, own, true);
    let asked = serde_json::to_value(browser.desk.request(&vault.lock()).unwrap()).unwrap();
    browser.desk.answer(&mut vault.lock(), asked["id"].as_u64().unwrap(), None, None).unwrap();
    assert!(page(3, own, true)["login"].is_null());
    assert_eq!(state(&job), "denied");
    assert!(!start("example.com")["error"].is_null(), "a no is not asked again at once");
}

#[test]
fn nothing_allowed_before_a_lock_counts_after_it() {
    let (_dir, vault, browser) = setup();
    let token = connect(&browser);
    vault.lock().set_value("assistant_login", Some("1")).unwrap();
    let start = || send(&browser, json!({ "cmd": "assistant", "op": "start", "kind": "login", "site": "example.com", "note": "x\u{202e}y" }));
    let page = || send(&browser, json!({ "cmd": "job", "kind": "login", "tab": 1, "url": "https://example.com", "host": "example.com", "path": "/login", "password": true, "token": token }));
    let relock = || {
        vault.lock().lock();
        vault.lock().unlock(MASTER, None).unwrap();
    };
    start();
    page();
    let asked = serde_json::to_value(browser.desk.request(&vault.lock()).unwrap()).unwrap();
    assert_eq!((&asked["path"], &asked["note"]), (&json!("/login"), &json!("x y")), "hidden marks are taken out");
    relock();
    assert!(browser.desk.request(&vault.lock()).unwrap().is_none(), "the question is gone");
    assert!(browser.desk.answer(&mut vault.lock(), asked["id"].as_u64().unwrap(), asked["choices"][0]["id"].as_str(), None).is_err());

    let job = start()["job"].clone();
    page();
    let asked = serde_json::to_value(browser.desk.request(&vault.lock()).unwrap()).unwrap();
    browser.desk.answer(&mut vault.lock(), asked["id"].as_u64().unwrap(), asked["choices"][0]["id"].as_str(), None).unwrap();
    relock();
    assert!(page()["login"].is_null(), "an old yes gives nothing");
    assert_eq!(send(&browser, json!({ "cmd": "assistant", "op": "wait", "job": job }))["state"], "gone");
}

#[test]
fn a_card_for_an_assistant_goes_only_to_the_box_the_person_was_shown() {
    let (_dir, vault, browser) = setup();
    let token = connect(&browser);
    vault.lock().set_value("assistant_card", Some("1")).unwrap();
    let item = VaultItem {
        id: String::new(),
        category: Category::Card,
        favorite: false,
        created_at: 0,
        updated_at: 0,
        unreadable: false,
        payload: ItemPayload { title: "Spare".into(), card_number: "4242424242424242".into(), card_cvv: "123".into(), ..Default::default() },
    };
    let card = vault.lock().save_item(item).unwrap().id;
    let started = send(&browser, json!({ "cmd": "assistant", "op": "start", "kind": "card", "site": "shop.test", "note": "$20, a book" }));
    let page = |url: &str, host: &str| send(&browser, json!({ "cmd": "job", "kind": "card", "tab": 1, "url": url, "host": host, "token": token }));
    page("https://shop.test", "js.payco.test");
    assert!(browser.desk.request(&vault.lock()).unwrap().is_none(), "waits for the other frames first");
    std::thread::sleep(std::time::Duration::from_millis(3600));
    page("https://shop.test", "js.payco.test");
    let asked = serde_json::to_value(browser.desk.request(&vault.lock()).unwrap()).unwrap();
    assert_eq!((&asked["host"], &asked["choices"][0]["detail"]), (&json!("js.payco.test"), &json!("4242")));
    browser.desk.answer(&mut vault.lock(), asked["id"].as_u64().unwrap(), Some(&card), None).unwrap();
    assert!(page("https://shop.test", "ads.test")["card"].is_null(), "not another frame");
    assert!(page("https://other.test", "js.payco.test")["card"].is_null(), "not another page");
    assert_eq!(page("https://shop.test", "js.payco.test")["card"]["number"], "4242424242424242");
    assert_eq!(page("https://shop.test", "js.payco.test")["card"]["code"], "123", "the code can be in a second frame of the same company");
    std::thread::sleep(std::time::Duration::from_millis(4200));
    assert!(page("https://shop.test", "js.payco.test")["card"].is_null(), "and then it is over");
    let wait = |job: &Value| send(&browser, json!({ "cmd": "assistant", "op": "wait", "job": job }));
    assert_eq!(wait(&started["job"]), json!({ "id": null, "state": "done", "page": "shop.test" }));

    let started = send(&browser, json!({ "cmd": "assistant", "op": "start", "kind": "card", "site": "shop.test", "note": "$20, a book" }));
    page("https://shop.test", "ads.test");
    page("https://shop.test", "js.payco.test");
    assert_eq!(wait(&started["job"])["state"], "unsure", "never guesses between two companies");
}

fn assistant(browser: &Browser, op: &str, more: Value) -> Value {
    let mut message = json!({ "cmd": "assistant", "op": op });
    message.as_object_mut().unwrap().extend(more.as_object().unwrap().clone());
    send(browser, message)
}

#[test]
fn each_switch_works_on_its_own_and_everything_is_written_down() {
    let (_dir, vault, browser) = setup();
    let token = connect(&browser);
    let start = |kind: &str| assistant(&browser, "start", json!({ "kind": kind, "site": "example.com", "note": "x", "forms": true }));
    for kind in ["login", "signup", "card"] {
        assert!(start(kind)["error"].as_str().unwrap().contains("turned off"), "{kind}");
    }
    vault.lock().set_value("assistant_login", Some("1")).unwrap();
    assert!(start("signup")["error"].as_str().unwrap().contains("turned off"));
    assert!(start("card")["error"].as_str().unwrap().contains("turned off"));
    let page = |kind: &str| send(&browser, json!({ "cmd": "job", "kind": kind, "tab": 1, "url": "https://accounts.example.com", "host": "accounts.example.com", "path": "/login", "password": true, "token": token }));
    assert_eq!(page("card")["off"], true);

    // Answered in the AI app
    vault.lock().set_value("assistant_where", Some("chat")).unwrap();
    let job = start("login")["job"].clone();
    page("login");
    assert!(browser.desk.request(&vault.lock()).unwrap().is_none(), "not asked twice, in two places");
    let ask = assistant(&browser, "wait", json!({ "job": job }))["ask"].clone();
    assert_eq!((&ask["page"], &ask["choices"][0]["detail"]), (&json!("accounts.example.com"), &json!("a•••")));
    assert!(page("login")["login"].is_null());
    let item = ask["choices"][0]["id"].clone();
    assert!(!assistant(&browser, "answer", json!({ "job": 99, "item": item }))["error"].is_null());
    assert!(assistant(&browser, "answer", json!({ "job": job, "item": item }))["error"].is_null());
    assert_eq!(page("login")["login"]["password"], "Made-up-One-1!");
    assert_eq!(assistant(&browser, "wait", json!({ "job": job }))["state"], "done");

    // The person wants to answer in Ahiram only
    vault.lock().set_value("assistant_where", Some("strongbox")).unwrap();
    let job = start("login")["job"].clone();
    page("login");
    assert!(assistant(&browser, "wait", json!({ "job": job }))["ask"].is_null());
    assert!(!assistant(&browser, "answer", json!({ "job": job, "item": item }))["error"].is_null(), "The assistant's side can't answer then");
    assert_eq!(assistant(&browser, "wait", json!({ "job": job, "client": 77 }))["state"], "gone", "nor can another copy go on with it");
    browser.desk.answer(&mut vault.lock(), job.as_u64().unwrap(), item.as_str(), None).unwrap();
    assert_eq!(page("login")["login"]["username"], "ada");
    assistant(&browser, "wait", json!({ "job": job }));

    // Given up before any question: not worth a line, and it doesn't push others out
    let job = start("login")["job"].clone();
    assistant(&browser, "drop", json!({ "job": job }));

    // Switched off in the middle: an open request ends
    vault.lock().set_value("assistant_where", Some("chat")).unwrap();
    let job = start("login")["job"].clone();
    page("login");
    assistant(&browser, "answer", json!({ "job": job, "item": item }));
    vault.lock().set_value("assistant_login", None).unwrap();
    assert_eq!(page("login")["off"], true, "turning a switch off works at once");
    assert_eq!(assistant(&browser, "wait", json!({ "job": job }))["state"], "denied");

    let list = vault.lock().activity().unwrap();
    let seen: Vec<_> = list.iter().map(|a| (a.kind.as_str(), a.site.as_str(), a.used.as_str(), a.result.as_str())).collect();
    assert_eq!(seen, [
        ("login", "accounts.example.com", "ada", "You turned this off"),
        ("login", "accounts.example.com", "ada", "Signed in"),
        ("login", "accounts.example.com", "ada", "Signed in"),
    ]);
}

#[test]
fn the_ahiram_window_asks_unless_the_ai_app_was_chosen() {
    let (_dir, vault, browser) = setup();
    let token = connect(&browser);
    vault.lock().set_value("assistant_login", Some("1")).unwrap();
    assert!(!ahiram_lib::assistant::answers_in_chat(&vault.lock()).unwrap());

    let job = assistant(&browser, "start", json!({ "kind": "login", "site": "example.com", "note": "x", "forms": true }))["job"].clone();
    send(&browser, json!({ "cmd": "job", "kind": "login", "tab": 1, "url": "https://example.com", "host": "example.com", "password": true, "token": token }));
    assert!(assistant(&browser, "wait", json!({ "job": job }))["ask"].is_null(), "the AI app gets no form");
    assert!(!assistant(&browser, "answer", json!({ "job": job, "item": "x" }))["error"].is_null(), "and can't answer");
    assert!(browser.desk.request(&vault.lock()).unwrap().is_some(), "the window asks");
}

#[test]
fn a_new_account_is_saved_before_the_page_gets_its_password() {
    let (_dir, vault, browser) = setup();
    let token = connect(&browser);
    vault.lock().set_value("assistant_signup", Some("1")).unwrap();
    vault.lock().set_value("assistant_where", Some("chat")).unwrap();
    let sign_up = |name: &str| {
        let job = assistant(&browser, "start", json!({ "kind": "signup", "site": "new.test", "note": "x", "username": "ai-said@example.com", "forms": true }))["job"].clone();
        let page = || send(&browser, json!({ "cmd": "job", "kind": "signup", "tab": 1, "url": "https://new.test", "host": "new.test", "password": true, "token": token }));
        page();
        assert_eq!(assistant(&browser, "wait", json!({ "job": job }))["ask"]["username"], "ai-said@example.com");
        assistant(&browser, "answer", json!({ "job": job, "username": name }));
        (page()["signup"].clone(), assistant(&browser, "wait", json!({ "job": job }))["state"].clone())
    };
    let (given, state) = sign_up("me@example.com");
    assert_eq!((&given["username"], &state), (&json!("me@example.com"), &json!("done")), "the person's own words count");
    let saved = vault.lock().list_items(Some("new.test"), None, None, false).unwrap();
    assert_eq!(saved.len(), 1);
    assert_eq!(vault.lock().reveal_secret(&saved[0].id, "password").unwrap(), given["password"].as_str().unwrap());
    let (given, state) = sign_up("ME@example.com");
    assert_eq!((given, state), (Value::Null, json!("exists")), "an account that exists is never replaced");
    assert_eq!(vault.lock().list_items(Some("new.test"), None, None, false).unwrap().len(), 1);
}

#[test]
fn away_time_opens_ahiram_for_the_assistant_only() {
    let (_dir, vault, browser) = setup();
    let token = connect(&browser);
    vault.lock().set_value("assistant_login", Some("1")).unwrap();
    vault.lock().set_value("assistant_where", Some("chat")).unwrap();
    let start = || assistant(&browser, "start", json!({ "kind": "login", "site": "example.com", "note": "x", "forms": true }));
    let page = || send(&browser, json!({ "cmd": "job", "kind": "login", "tab": 1, "url": "https://example.com", "host": "example.com", "password": true, "token": token }));

    vault.lock().rest();
    assert_eq!(start()["error"], "locked", "without away time, a locked screen locks everything");
    assert!(vault.lock().set_away(4).is_err(), "and it can't be turned on from outside");
    vault.lock().unlock(MASTER, None).unwrap();

    vault.lock().set_away(4).unwrap();
    vault.lock().rest();
    assert!(vault.lock().status().unwrap().locked, "the window shows the unlock page");
    assert!(vault.lock().list_items(None, None, None, false).is_err());
    assert!(vault.lock().set_away(8).is_err());
    assert!(vault.lock().activity().is_err());
    for cmd in ["status", "list", "cards", "fill", "generate", "save"] {
        assert_eq!(send(&browser, json!({ "cmd": cmd, "url": "https://example.com", "token": token }))["error"], "locked", "{cmd}");
    }
    let job = start()["job"].clone();
    page();
    let item = assistant(&browser, "wait", json!({ "job": job }))["ask"]["choices"][0]["id"].clone();
    assistant(&browser, "answer", json!({ "job": job, "item": item }));
    assert_eq!(page()["login"]["password"], "Made-up-One-1!", "a request the person allowed still works");
    assert!(vault.lock().list_items(None, None, None, false).is_err(), "and it is locked again right after");

    vault.lock().end_away_for_tests();
    assert_eq!(start()["error"], "locked", "it ends by itself");
    vault.lock().maybe_autolock();
    vault.lock().unlock(MASTER, None).unwrap();
    assert_eq!(vault.lock().away_until(), 0, "and when the person is back");
    vault.lock().set_away(4).unwrap();
    vault.lock().rest();
    vault.lock().lock();
    assert_eq!(start()["error"], "locked", "Lock and sleep lock everything");
}

#[test]
fn an_old_chrome_link_follows_the_renamed_program() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("chrome-link.json");
    ahiram_lib::browser::refresh_link(dir.path()).unwrap();
    assert!(!file.exists(), "nothing is made when Chrome was never connected");

    std::fs::write(&file, br#"{ "name": "com.strongbox.app", "path": "C:\\Strongbox\\strongbox.exe" }"#).unwrap();
    ahiram_lib::browser::refresh_link(dir.path()).unwrap();
    let link: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    assert_eq!(link["path"], serde_json::json!(std::env::current_exe().unwrap()));
    let extensions = link["allowed_origins"].as_array().unwrap().clone();
    assert!(!extensions.is_empty());

    // The program is in the right place, but the link was made before it knew every extension
    let mut old = link;
    old["allowed_origins"] = serde_json::json!(["chrome-extension://an-older-one/"]);
    std::fs::write(&file, serde_json::to_vec(&old).unwrap()).unwrap();
    ahiram_lib::browser::refresh_link(dir.path()).unwrap();
    let link: serde_json::Value = serde_json::from_slice(&std::fs::read(&file).unwrap()).unwrap();
    assert_eq!(link["allowed_origins"].as_array().unwrap(), &extensions);
}

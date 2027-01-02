//! A normal USB stick as a key. Folders stand in for sticks, and the chip's answer is made up.
use std::fs;
use std::path::{Path, PathBuf};

use ahiram_lib::hello::{self, Ticket, Way};
use ahiram_lib::stick::{self, Drive, StickSecret};
use ahiram_lib::vault::VaultService;
use sha2::{Digest, Sha256};

const PW: &str = "Copper-Meadow-Lantern-91-TEST";

fn sign(challenge: &[u8]) -> Vec<u8> {
    (0u8..8).flat_map(|n| Sha256::digest([b"made-up chip", challenge, &[n]].concat()).to_vec()).collect()
}

fn drive(root: &Path, serial: &str) -> Drive {
    Drive { root: root.to_path_buf(), label: "Made-up stick".into(), hardware: format!("Maker|Stick|{serial}") }
}

struct Trial {
    dir: tempfile::TempDir,
    _stick: tempfile::TempDir,
    drive: Drive,
    vault: VaultService,
}

fn trial() -> Trial {
    let (dir, folder) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    let mut vault = VaultService::for_tests(dir.path().to_path_buf());
    vault.create_vault(PW).unwrap();
    let drive = drive(folder.path(), "1234");
    let mut ticket = vault.begin_hello_setup(Way::Stick, PW).unwrap();
    ticket.stick = vec![StickSecret::new(&drive, &stick::new_id(), 0)];
    ticket.stick[0].write().unwrap();
    vault.finish_hello_setup(&ticket, &sign(&ticket.challenge)).unwrap();
    vault.lock();
    Trial { dir, _stick: folder, drive, vault }
}

impl Trial {
    fn ask(&self, drives: &[Drive]) -> Result<Ticket, String> {
        let mut ticket = self.vault.begin_hello_unlock(Way::Stick).map_err(|e| e.to_string())?;
        hello::find_stick(&mut ticket, self.dir.path(), drives).map_err(|e| e.to_string())?;
        Ok(ticket)
    }

    /// Opens, without giving the stick a new secret.
    fn open(&mut self, drives: &[Drive]) -> Result<Ticket, String> {
        let ticket = self.ask(drives)?;
        self.vault.finish_hello_unlock(&ticket, &sign(&ticket.challenge)).map_err(|e| e.to_string())?;
        assert!(!self.vault.status().unwrap().locked);
        Ok(ticket)
    }

    fn renew(&self, ticket: &Ticket) -> StickSecret {
        self.vault.renew_stick(ticket, &sign(&ticket.challenge)).unwrap().expect("a new secret")
    }

    /// Everything the app does when the stick is plugged in, and then locks again.
    fn whole_unlock(&mut self, drives: &[Drive]) -> Result<(), String> {
        let ticket = self.open(drives)?;
        let fresh = self.renew(&ticket);
        fresh.write().unwrap();
        self.vault.settle_stick(&fresh).unwrap();
        fresh.remove_older();
        self.vault.lock();
        Ok(())
    }
}

fn key_files(root: &Path) -> Vec<PathBuf> {
    let mut all: Vec<PathBuf> = fs::read_dir(root.join("Ahiram key")).unwrap().map(|e| e.unwrap().path()).collect();
    all.sort();
    all
}

fn copy_to(from: &Path, to: &Path) {
    fs::create_dir_all(to.join("Ahiram key")).unwrap();
    for file in key_files(from) {
        fs::copy(&file, to.join("Ahiram key").join(file.file_name().unwrap())).unwrap();
    }
}

#[test]
fn the_stick_opens_the_vault_again_and_again_with_another_code_each_time() {
    let mut t = trial();
    assert!(t.vault.status().unwrap().stick_enabled);
    let drives = [t.drive.clone()];
    let mut seen = Vec::new();
    for _ in 0..4 {
        let files = key_files(&t.drive.root);
        assert_eq!(files.len(), 3, "three copies, and no old code stays on the stick");
        let text = fs::read_to_string(&files[0]).unwrap();
        assert!(files.iter().all(|f| fs::read_to_string(f).unwrap() == text));
        assert!(!seen.contains(&text));
        seen.push(text);
        t.whole_unlock(&drives).unwrap();
        assert!(!hello::stick_is_behind(t.dir.path()));
    }
}

#[test]
fn without_the_stick_nothing_opens_and_the_master_password_still_works() {
    let mut t = trial();
    assert!(t.ask(&[]).err().unwrap().contains("Plug in your USB stick"));
    // Also when the first check is skipped.
    let ticket = t.vault.begin_hello_unlock(Way::Stick).unwrap();
    assert!(t.vault.finish_hello_unlock(&ticket, &sign(&ticket.challenge)).is_err());
    assert!(t.vault.status().unwrap().locked);
    t.vault.unlock(PW, None).unwrap();
}

#[test]
fn the_stick_without_the_answer_of_the_chip_opens_nothing() {
    let mut t = trial();
    let ticket = t.ask(&[t.drive.clone()]).unwrap();
    for wrong in [vec![0u8; 256], ticket.challenge.clone(), sign(b"another PC")] {
        assert!(t.vault.finish_hello_unlock(&ticket, &wrong).is_err());
        assert!(t.vault.status().unwrap().locked);
    }
}

#[test]
fn files_copied_to_another_stick_do_not_work() {
    let mut t = trial();
    let other = tempfile::tempdir().unwrap();
    copy_to(&t.drive.root, other.path());
    let err = t.open(&[drive(other.path(), "9999")]).err().unwrap();
    assert!(err.contains("may be a copy"), "{err}");
    assert!(t.vault.status().unwrap().locked);
}

/// The worst copy: it also pretends to be the same stick.
#[test]
fn a_perfect_copy_stops_working_once_the_real_stick_was_used() {
    let mut t = trial();
    let other = tempfile::tempdir().unwrap();
    copy_to(&t.drive.root, other.path());
    let copy = drive(other.path(), "1234");
    t.whole_unlock(&[t.drive.clone()]).unwrap();
    let err = t.open(&[copy]).err().unwrap();
    assert!(err.contains("old code"), "{err}");
    t.whole_unlock(&[t.drive.clone()]).unwrap();
}

#[test]
fn if_a_perfect_copy_is_used_first_the_real_stick_says_so() {
    let mut t = trial();
    let other = tempfile::tempdir().unwrap();
    copy_to(&t.drive.root, other.path());
    t.whole_unlock(&[drive(other.path(), "1234")]).unwrap();
    let err = t.open(&[t.drive.clone()]).err().unwrap();
    assert!(err.contains("Someone may have used a copy"), "{err}");
}

/// Pulled out before, while and after the new code was written. The stick must open the vault every time.
#[test]
fn pulling_the_stick_out_at_any_moment_never_breaks_it() {
    for moment in ["before", "half", "written", "settled"] {
        let mut t = trial();
        let drives = [t.drive.clone()];
        t.whole_unlock(&drives).unwrap();
        let ticket = t.open(&drives).unwrap();
        let fresh = t.renew(&ticket);
        if moment != "before" {
            fresh.write().unwrap();
        }
        if moment == "half" {
            let new: Vec<_> = key_files(&t.drive.root).into_iter().filter(|f| fs::read_to_string(f).unwrap().contains("\"count\":2")).collect();
            assert_eq!(new.len(), 3);
            fs::write(&new[0], b"{\"version\":1,\"cou").unwrap();
            fs::remove_file(&new[1]).unwrap();
            fs::remove_file(&new[2]).unwrap();
        }
        if moment == "settled" {
            t.vault.settle_stick(&fresh).unwrap();
        }
        assert_eq!(hello::stick_is_behind(t.dir.path()), moment != "settled", "{moment}");
        t.vault.lock();
        for _ in 0..3 {
            t.whole_unlock(&drives).unwrap_or_else(|err| panic!("{moment}: {err}"));
        }
        assert_eq!(key_files(&t.drive.root).len(), 3, "{moment}");
        assert!(!hello::stick_is_behind(t.dir.path()));
    }
}

#[test]
fn damaged_or_huge_files_on_the_stick_are_refused_calmly() {
    let mut t = trial();
    for content in [vec![], b"{}".to_vec(), vec![b'['; 5_000_000], vec![0xff; 103], b"{\"version\":1,\"count\":18446744073709551615,\"secret_hex\":\"00\"}".to_vec()] {
        for file in key_files(&t.drive.root) {
            fs::write(file, &content).unwrap();
        }
        let err = t.open(&[t.drive.clone()]).err().unwrap();
        assert!(err.contains("is damaged"), "{err}");
    }
    t.vault.unlock(PW, None).unwrap();
}

/// Seen on a real stick: four bytes of a code came back wrong, and other files were gone.
#[test]
fn one_good_copy_of_the_code_is_enough() {
    for good in 0..3 {
        let mut t = trial();
        for (n, file) in key_files(&t.drive.root).iter().enumerate() {
            match (n + 3 - good) % 3 {
                0 => {}
                1 => {
                    let mut bytes = fs::read(file).unwrap();
                    bytes[16..20].copy_from_slice(&[0x10, 0, 0, 0]);
                    fs::write(file, bytes).unwrap();
                }
                _ => fs::remove_file(file).unwrap(),
            }
        }
        t.whole_unlock(&[t.drive.clone()]).unwrap();
        assert_eq!(key_files(&t.drive.root).len(), 3, "the next code has all its copies again");
    }
}

/// The old code was not removed, and the new one reads wrong. That is damage, and no copy.
#[test]
fn an_old_code_beside_a_damaged_new_one_is_not_called_a_copy() {
    let mut t = trial();
    let drives = [t.drive.clone()];
    let old: Vec<_> = key_files(&t.drive.root).into_iter().map(|f| (f.clone(), fs::read(f).unwrap())).collect();
    t.whole_unlock(&drives).unwrap();
    let new: Vec<_> = key_files(&t.drive.root).into_iter().map(|f| (f.clone(), fs::read(f).unwrap())).collect();
    for (file, bytes) in &old {
        fs::write(file, bytes).unwrap();
    }
    for (file, _) in &new {
        fs::write(file, b"{\"ver").unwrap();
    }
    let err = t.open(&drives).err().unwrap();
    assert!(err.contains("is damaged"), "{err}");
    // A count that was changed to fit the other files is not believed.
    let text = String::from_utf8(new[0].1.clone()).unwrap().replace("\"count\":1", "\"count\":8");
    fs::write(&new[0].0, text).unwrap();
    assert!(t.open(&drives).err().unwrap().contains("is damaged"));
    // One good copy comes back at the next look.
    fs::write(&new[2].0, &new[2].1).unwrap();
    t.whole_unlock(&drives).unwrap();
    // Only the old code, and no trace of a newer one: that can be a copy.
    for file in key_files(&t.drive.root) {
        fs::remove_file(file).unwrap();
    }
    for (file, bytes) in &old {
        fs::write(file, bytes).unwrap();
    }
    let ticket = t.ask(&drives).unwrap();
    let err = t.vault.finish_hello_unlock(&ticket, &sign(&ticket.challenge)).unwrap_err().to_string();
    assert!(err.contains("Someone may have used a copy"), "{err}");
}

#[test]
fn a_stick_that_lost_its_code_says_so() {
    let mut t = trial();
    fs::remove_dir_all(t.drive.root.join("Ahiram key")).unwrap();
    let err = t.open(&[t.drive.clone()]).err().unwrap();
    assert!(err.contains("has no code for this vault"), "{err}");
}

#[test]
fn the_stick_holds_nothing_about_the_vault_or_its_owner() {
    let t = trial();
    let file = key_files(&t.drive.root).remove(0);
    let json: serde_json::Value = serde_json::from_slice(&fs::read(&file).unwrap()).unwrap();
    let mut names: Vec<&String> = json.as_object().unwrap().keys().collect();
    names.sort();
    assert_eq!(names, ["count", "secret_hex", "version"]);
    let vault_id = t.vault.status().unwrap().vault_id.unwrap();
    assert!(!file.to_string_lossy().contains(&vault_id));
}

#[test]
fn turning_it_off_makes_a_lost_stick_useless() {
    let mut t = trial();
    let id = hello::stick_id(t.dir.path()).unwrap();
    t.vault.unlock(PW, None).unwrap();
    t.vault.turn_off_hello(Way::Stick).unwrap();
    t.vault.lock();
    assert!(t.open(&[t.drive.clone()]).is_err());
    assert!(!t.vault.status().unwrap().stick_enabled);
    // And if it is plugged in, only Ahiram's own files go.
    fs::write(t.drive.root.join("holiday.txt"), "made up").unwrap();
    stick::forget(&[t.drive.clone()], &id);
    assert!(!t.drive.root.join("Ahiram key").exists() && t.drive.root.join("holiday.txt").exists());
}

#[test]
fn pulling_the_stick_out_locks_only_what_the_stick_opened() {
    let mut t = trial();
    assert!(t.vault.opened_with().is_none());
    let ticket = t.open(&[t.drive.clone()]).unwrap();
    let (locks, stick) = t.vault.opened_with().unwrap();
    assert!(stick.is_still_there());
    // While the code is being replaced, the stick counts as plugged in all the time.
    let fresh = t.renew(&ticket);
    fresh.write().unwrap();
    assert!(stick.is_still_there());
    t.vault.settle_stick(&fresh).unwrap();
    fresh.remove_older();
    assert!(stick.is_still_there());

    let away = t.drive.root.with_extension("away");
    fs::rename(&t.drive.root, &away).unwrap();
    assert!(!stick.is_still_there());
    t.vault.set_away(2).unwrap(); // also when the person is away
    assert!(t.vault.lock_without_stick(locks));
    assert!(t.vault.is_locked() && t.vault.opened_with().is_none() && t.vault.away_until() == 0);
    fs::rename(&away, &t.drive.root).unwrap();

    // Opened with the Master Password meanwhile: the old news about the stick no longer counts.
    t.vault.unlock(PW, None).unwrap();
    assert!(!t.vault.lock_without_stick(locks) && !t.vault.is_locked());
    assert!(t.vault.opened_with().is_none());
}

#[test]
fn hello_and_the_stick_are_separate() {
    let mut t = trial();
    let hello_sign = |ticket: &Ticket| sign(&[b"hello", ticket.challenge.as_slice()].concat());
    assert!(!t.vault.status().unwrap().hello_enabled);
    assert!(t.vault.begin_hello_unlock(Way::Hello).is_err());
    t.vault.unlock(PW, None).unwrap();
    let ticket = t.vault.begin_hello_setup(Way::Hello, PW).unwrap();
    t.vault.finish_hello_setup(&ticket, &hello_sign(&ticket)).unwrap();
    t.vault.lock();

    let ticket = t.vault.begin_hello_unlock(Way::Hello).unwrap();
    t.vault.finish_hello_unlock(&ticket, &hello_sign(&ticket)).unwrap();
    assert!(t.vault.opened_with().is_none(), "opened without the stick, so the stick may go");
    t.vault.lock();
    t.whole_unlock(&[t.drive.clone()]).unwrap();

    t.vault.unlock(PW, None).unwrap();
    t.vault.turn_off_hello(Way::Hello).unwrap();
    t.vault.lock();
    t.whole_unlock(&[t.drive.clone()]).unwrap();

    // The file of the stick is no use in the place of the other one.
    fs::copy(t.dir.path().join("stick.key"), t.dir.path().join("hello.key")).unwrap();
    assert!(t.vault.begin_hello_unlock(Way::Hello).is_err());
}

#[test]
fn a_new_master_password_or_two_weeks_stop_the_stick() {
    let mut t = trial();
    t.vault.set_now_for_tests(ahiram_lib::vault::now_secs() + 15 * 86_400);
    assert!(t.vault.status().unwrap().hello_requires_master_password);
    assert!(t.ask(&[t.drive.clone()]).err().unwrap().contains("Master Password"));
    t.vault.unlock(PW, None).unwrap();
    t.vault.change_master_password_and_rotate_key(PW, "Marble-Tundra-Whistle-73-TEST", None, false).unwrap();
    assert!(!t.vault.status().unwrap().stick_enabled && !t.dir.path().join("stick.key").exists());
}

/// Asks the real chip, if this machine has one. Build machines usually don't.
#[cfg(windows)]
#[test]
fn the_chip_gives_the_same_answer_every_time_and_forgets() {
    use ahiram_lib::chip;
    if !chip::is_here() {
        println!("LIVE_CHIP none");
        return;
    }
    let name = format!("Ahiram-test-{}", stick::new_id());
    chip::create_key(&name).unwrap();
    let first = chip::sign(&name, b"question").unwrap();
    assert!(first.len() == 256 && *first == *chip::sign(&name, b"question").unwrap());
    assert!(*first != *chip::sign(&name, b"another").unwrap());
    chip::delete_key(&name);
    assert!(chip::sign(&name, b"question").is_err());
    println!("LIVE_CHIP works");
}

/// Asks the real Windows. A build machine has no stick, so this only proves that looking works.
#[test]
fn looking_for_sticks_never_lists_the_system_drive() {
    let found = stick::drives();
    println!("LIVE_STICKS {found:?}");
    assert!(found.iter().all(|d| !d.root.to_string_lossy().starts_with("C:")));
}

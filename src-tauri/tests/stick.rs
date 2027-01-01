//! A normal USB stick as an extra lock for Windows Hello. Folders stand in for sticks, and the chip's answer is made up.
use std::fs;
use std::path::{Path, PathBuf};

use ahiram_lib::hello::{self, Ticket};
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
    let mut ticket = vault.begin_hello_setup(PW).unwrap();
    ticket.stick = vec![StickSecret::new(&drive, &stick::new_id(), 0)];
    ticket.stick[0].write().unwrap();
    vault.finish_hello_setup(&ticket, &sign(&ticket.challenge)).unwrap();
    vault.lock();
    Trial { dir, _stick: folder, drive, vault }
}

impl Trial {
    fn ask(&self, drives: &[Drive]) -> Result<Ticket, String> {
        let mut ticket = self.vault.begin_hello_unlock().map_err(|e| e.to_string())?;
        hello::find_stick(&mut ticket, hello::stick_id(self.dir.path()).as_deref(), drives).map_err(|e| e.to_string())?;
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
    assert!(t.vault.status().unwrap().hello_needs_stick);
    let drives = [t.drive.clone()];
    let mut seen = Vec::new();
    for _ in 0..4 {
        let files = key_files(&t.drive.root);
        assert_eq!(files.len(), 1, "no old code stays on the stick");
        let text = fs::read_to_string(&files[0]).unwrap();
        assert!(!seen.contains(&text));
        seen.push(text);
        t.whole_unlock(&drives).unwrap();
        assert!(!hello::stick_is_behind(t.dir.path()));
    }
}

#[test]
fn without_the_stick_the_pin_alone_opens_nothing_and_the_master_password_still_works() {
    let mut t = trial();
    assert!(t.ask(&[]).err().unwrap().contains("Plug in your USB stick"));
    // Also when the check before the PIN is skipped.
    let ticket = t.vault.begin_hello_unlock().unwrap();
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
            let newest = key_files(&t.drive.root).into_iter().max_by_key(|f| fs::read_to_string(f).unwrap().contains("\"count\":2")).unwrap();
            fs::write(newest, b"{\"version\":1,\"cou").unwrap();
        }
        if moment == "settled" {
            t.vault.settle_stick(&fresh).unwrap();
        }
        assert_eq!(hello::stick_is_behind(t.dir.path()), moment != "settled", "{moment}");
        t.vault.lock();
        for _ in 0..3 {
            t.whole_unlock(&drives).unwrap_or_else(|err| panic!("{moment}: {err}"));
        }
        assert_eq!(key_files(&t.drive.root).len(), 1, "{moment}");
        assert!(!hello::stick_is_behind(t.dir.path()));
    }
}

#[test]
fn damaged_or_huge_files_on_the_stick_are_refused_calmly() {
    let mut t = trial();
    let file = key_files(&t.drive.root).remove(0);
    for content in [vec![], b"{}".to_vec(), vec![b'['; 5_000_000], b"{\"version\":1,\"count\":18446744073709551615,\"secret_hex\":\"00\"}".to_vec()] {
        fs::write(&file, content).unwrap();
        assert!(t.open(&[t.drive.clone()]).is_err());
    }
    t.vault.unlock(PW, None).unwrap();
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
    t.vault.turn_off_hello().unwrap();
    t.vault.lock();
    assert!(t.open(&[t.drive.clone()]).is_err());
    assert!(!t.vault.status().unwrap().hello_needs_stick);
    // And if it is plugged in, only Ahiram's own files go.
    fs::write(t.drive.root.join("holiday.txt"), "made up").unwrap();
    stick::forget(&[t.drive.clone()], &id);
    assert!(!t.drive.root.join("Ahiram key").exists() && t.drive.root.join("holiday.txt").exists());
}

/// Asks the real Windows. A build machine has no stick, so this only proves that looking works.
#[test]
fn looking_for_sticks_never_lists_the_system_drive() {
    let found = stick::drives();
    println!("LIVE_STICKS {found:?}");
    assert!(found.iter().all(|d| !d.root.to_string_lossy().starts_with("C:")));
}

//! A normal USB stick as a key for the vault. `hello.rs` does the rest.
//!
//! A real security key has a chip that never gives its secret away. A normal stick can only store files, and files can
//! be copied. So the stick works on one PC only: the signature from that PC's security chip is needed too. Its secret
//! is replaced at every use, and is tied to the stick's own serial number.

use std::fs;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use zeroize::{Zeroize, Zeroizing};

use crate::crypto;
use crate::error::{AppError, AppResult};

const FOLDER: &str = "Ahiram key";
const VERSION: u32 = 1;
/// Cheap and old sticks lose or change bytes, which was seen on a real one. One good copy is enough.
const COPIES: [&str; 3] = ["", "-copy1", "-copy2"];

/// A USB stick that is plugged in now.
#[derive(Debug, Clone)]
pub struct Drive {
    pub root: PathBuf,
    pub label: String,
    /// What the stick says about itself: maker, product and serial number.
    pub hardware: String,
}

#[derive(Serialize, Deserialize)]
struct StickFile {
    version: u32,
    count: u64,
    secret_hex: String,
}

impl Drop for StickFile {
    fn drop(&mut self) {
        self.secret_hex.zeroize();
    }
}

/// One secret, on one stick.
pub struct StickSecret {
    drive: Drive,
    pub(crate) id: String,
    pub(crate) count: u64,
    secret: Zeroizing<Vec<u8>>,
}

/// The stick that opened the vault. When it is gone, the vault locks.
#[derive(Clone)]
pub struct PluggedIn {
    drive: Drive,
    id: String,
}

impl PluggedIn {
    /// Asks Windows, so never call this while holding the vault.
    pub fn is_still_there(&self) -> bool {
        is_in(std::slice::from_ref(&self.drive), &self.id)
    }
}

pub fn new_id() -> String {
    hex::encode(crypto::random_bytes(16))
}

/// Two sets of files take turns, so that the old secret is still there if the stick is pulled out while the new one is written.
fn files(drive: &Drive, id: &str, count: u64) -> [PathBuf; 3] {
    COPIES.map(|copy| drive.root.join(FOLDER).join(format!("{id}-{}{copy}.key", count % 2)))
}

fn all_files(drive: &Drive, id: &str) -> impl Iterator<Item = PathBuf> {
    files(drive, id, 0).into_iter().chain(files(drive, id, 1))
}

/// Whether a stick with this id is in, also when its codes can't be read any more.
pub fn is_in(drives: &[Drive], id: &str) -> bool {
    drives.iter().any(|drive| all_files(drive, id).any(|path| fs::metadata(path).is_ok()))
}

/// A count that doesn't fit the name of its file is damaged, and trusting it would replace the wrong files next time.
fn read_file(path: &Path, turn: u64) -> Option<StickFile> {
    let bytes = read_past_memory(path).ok()?;
    serde_json::from_slice(&bytes).ok().filter(|file: &StickFile| file.version == VERSION && file.count % 2 == turn)
}

/// The files for this count are there, but none of them can be read.
pub fn is_damaged(drives: &[Drive], id: &str, count: u64) -> bool {
    drives.iter().any(|drive| {
        let there: Vec<PathBuf> = files(drive, id, count).into_iter().filter(|path| fs::metadata(path).is_ok()).collect();
        !there.is_empty() && there.iter().all(|path| read_file(path, count % 2).is_none())
    })
}

/// Writes and flushes the file itself. No renaming: the other set of files is there if this goes wrong, and on a stick
/// a new name can stay in the memory of Windows for a while.
fn write_file(path: &Path, text: &[u8]) -> std::io::Result<()> {
    let mut file = fs::File::create(path)?;
    file.write_all(text)?;
    file.sync_all()
}

/// Reads from the stick itself, and not what Windows has in memory. On a real stick the first look after plugging it in gave
/// wrong bytes, and Windows kept answering with those for an hour. Reads 4 KB at most, and a code is much shorter.
#[cfg(windows)]
fn read_past_memory(path: &Path) -> std::io::Result<Zeroizing<Vec<u8>>> {
    use std::os::windows::fs::OpenOptionsExt;
    const NO_BUFFERING: u32 = 0x2000_0000;
    const BLOCK: usize = 4096; // such a read must start and end at whole blocks, also in memory
    let mut file = fs::OpenOptions::new().read(true).custom_flags(NO_BUFFERING).open(path)?;
    let mut room = Zeroizing::new(vec![0u8; 2 * BLOCK]);
    let start = room.as_ptr().align_offset(BLOCK);
    let got = file.read(&mut room[start..start + BLOCK])?;
    Ok(Zeroizing::new(room[start..start + got].to_vec()))
}

#[cfg(not(windows))]
fn read_past_memory(path: &Path) -> std::io::Result<Zeroizing<Vec<u8>>> {
    let mut bytes = Zeroizing::new(Vec::new());
    fs::File::open(path)?.take(4096).read_to_end(&mut bytes)?;
    Ok(bytes)
}

impl StickSecret {
    pub fn new(drive: &Drive, id: &str, count: u64) -> Self {
        Self { drive: drive.clone(), id: id.into(), count, secret: Zeroizing::new(crypto::random_bytes(32)) }
    }

    /// The secret that comes after this one, on the same stick.
    pub(crate) fn following(&self) -> Self {
        Self::new(&self.drive, &self.id, self.count.wrapping_add(1))
    }

    pub(crate) fn plugged_in(&self) -> PluggedIn {
        PluggedIn { drive: self.drive.clone(), id: self.id.clone() }
    }

    /// Always 64 bytes. The same files on another stick give something else.
    pub(crate) fn key_part(&self) -> Zeroizing<Vec<u8>> {
        Zeroizing::new([self.secret.as_slice(), Sha256::digest(self.drive.hardware.as_bytes()).as_slice()].concat())
    }

    pub fn write(&self) -> AppResult<()> {
        let text = Zeroizing::new(serde_json::to_vec(&StickFile {
            version: VERSION,
            count: self.count,
            secret_hex: hex::encode(&*self.secret),
        })?);
        fs::create_dir_all(self.drive.root.join(FOLDER))
            .map_err(|err| AppError::msg(format!("Ahiram couldn't write to the USB stick. {err}")))?;
        // Every copy has to be right. A stick that already gets one wrong is no good as a key.
        for path in files(&self.drive, &self.id, self.count) {
            write_file(&path, &text).map_err(|err| AppError::msg(format!("Ahiram couldn't write to the USB stick. {err}")))?;
            if !read_past_memory(&path).is_ok_and(|read| *read == *text) {
                return Err(AppError::msg("This USB stick didn't keep what Ahiram wrote to it. It may be wearing out, so use another one."));
            }
        }
        Ok(())
    }

    /// Only once this one works for certain.
    pub fn remove_older(&self) {
        for path in files(&self.drive, &self.id, self.count.wrapping_add(1)) {
            let _ = fs::remove_file(path);
        }
    }
}

/// Every secret with this id on the sticks that are plugged in, the newest first.
pub fn read(drives: &[Drive], id: &str) -> Vec<StickSecret> {
    let mut found: Vec<StickSecret> = drives
        .iter()
        .flat_map(|drive| [0, 1].map(|turn| files(drive, id, turn).map(|path| (drive, turn, path))))
        .flatten()
        .filter_map(|(drive, turn, path)| {
            let file = read_file(&path, turn)?;
            let secret = Zeroizing::new(hex::decode(&file.secret_hex).ok()?);
            (secret.len() == 32).then(|| StickSecret { drive: drive.clone(), id: id.into(), count: file.count, secret })
        })
        .collect();
    found.sort_by_key(|secret| std::cmp::Reverse(secret.count));
    found
}

pub fn forget(drives: &[Drive], id: &str) {
    for drive in drives {
        for path in all_files(drive, id) {
            let _ = fs::remove_file(path);
        }
        let _ = fs::remove_dir(drive.root.join(FOLDER)); // only works when it is empty
    }
}

/// The USB sticks that are plugged in. Can be slow, so never call this while holding the vault.
pub fn drives() -> Vec<Drive> {
    // For the automatic tests, whose machine has no stick. Not in the real app: only debug builds look at this.
    #[cfg(debug_assertions)]
    if let Ok(folder) = std::env::var("AHIRAM_PRETEND_STICK") {
        let root = PathBuf::from(folder);
        return if root.is_dir() { vec![Drive { root, label: "Trial stick".into(), hardware: "trial".into() }] } else { vec![] };
    }
    system::drives()
}

#[cfg(not(windows))]
mod system {
    pub fn drives() -> Vec<super::Drive> {
        Vec::new()
    }
}

#[cfg(windows)]
mod system {
    use super::Drive;
    use std::mem::size_of;
    use std::path::PathBuf;
    use windows::core::HSTRING;
    use windows::Win32::Foundation::{CloseHandle, HANDLE};
    use windows::Win32::Storage::FileSystem::{
        BusTypeUsb, CreateFileW, GetLogicalDrives, GetVolumeInformationW, FILE_FLAGS_AND_ATTRIBUTES, FILE_SHARE_READ, FILE_SHARE_WRITE,
        OPEN_EXISTING,
    };
    use windows::Win32::System::Diagnostics::Debug::{SetThreadErrorMode, SEM_FAILCRITICALERRORS, THREAD_ERROR_MODE};
    use windows::Win32::System::Ioctl::{
        PropertyStandardQuery, StorageDeviceProperty, IOCTL_STORAGE_QUERY_PROPERTY, STORAGE_DEVICE_DESCRIPTOR, STORAGE_PROPERTY_QUERY,
    };
    use windows::Win32::System::IO::DeviceIoControl;

    struct Open(HANDLE);

    impl Drop for Open {
        fn drop(&mut self) {
            let _ = unsafe { CloseHandle(self.0) };
        }
    }

    /// Maker, product and serial number, if this is a USB drive. Asking needs no right to read the drive.
    fn usb_hardware(letter: char) -> Option<String> {
        let mut answer = [0u64; 256]; // u64, so that it is aligned for the struct
        let size = size_of::<[u64; 256]>();
        let mut got = 0u32;
        unsafe {
            let name = HSTRING::from(format!("\\\\.\\{letter}:"));
            let share = FILE_SHARE_READ | FILE_SHARE_WRITE;
            let drive = Open(CreateFileW(&name, 0, share, None, OPEN_EXISTING, FILE_FLAGS_AND_ATTRIBUTES(0), None).ok()?);
            let query = STORAGE_PROPERTY_QUERY { PropertyId: StorageDeviceProperty, QueryType: PropertyStandardQuery, ..Default::default() };
            DeviceIoControl(
                drive.0,
                IOCTL_STORAGE_QUERY_PROPERTY,
                Some(&query as *const _ as *const _),
                size_of::<STORAGE_PROPERTY_QUERY>() as u32,
                Some(answer.as_mut_ptr() as *mut _),
                size as u32,
                Some(&mut got),
                None,
            )
            .ok()?;
        }
        let got = (got as usize).min(size);
        if got < size_of::<STORAGE_DEVICE_DESCRIPTOR>() {
            return None;
        }
        let about = unsafe { &*(answer.as_ptr() as *const STORAGE_DEVICE_DESCRIPTOR) };
        if about.BusType != BusTypeUsb {
            return None;
        }
        let bytes = unsafe { std::slice::from_raw_parts(answer.as_ptr() as *const u8, got) };
        let text = |offset: u32| match offset as usize {
            0 => String::new(),
            start => {
                let rest = bytes.get(start..).unwrap_or_default();
                let end = rest.iter().position(|b| *b == 0).unwrap_or(rest.len());
                String::from_utf8_lossy(&rest[..end]).trim().to_string()
            }
        };
        Some([about.VendorIdOffset, about.ProductIdOffset, about.SerialNumberOffset].map(text).join("|"))
    }

    /// The name of the stick, or nothing if there is no readable disk in it.
    fn label(root: &str) -> Option<String> {
        let mut name = [0u16; 261];
        unsafe { GetVolumeInformationW(&HSTRING::from(root), Some(&mut name), None, None, None, None).ok()? };
        let end = name.iter().position(|c| *c == 0).unwrap_or(name.len());
        Some(String::from_utf16_lossy(&name[..end]))
    }

    pub fn drives() -> Vec<Drive> {
        // Without this, Windows may show its own "no disk" message for an empty card reader.
        let mut before = THREAD_ERROR_MODE(0);
        let changed = unsafe { SetThreadErrorMode(SEM_FAILCRITICALERRORS, Some(&mut before)) }.is_ok();
        let letters = unsafe { GetLogicalDrives() };
        let found = ('A'..='Z')
            .enumerate()
            .filter(|(bit, _)| letters & (1 << bit) != 0)
            .filter_map(|(_, letter)| {
                let root = format!("{letter}:\\");
                let hardware = usb_hardware(letter)?;
                let name = label(&root)?;
                let label = if name.is_empty() { format!("USB stick ({letter}:)") } else { format!("{name} ({letter}:)") };
                Some(Drive { root: PathBuf::from(root), label, hardware })
            })
            .collect();
        if changed {
            let _ = unsafe { SetThreadErrorMode(before, None) };
        }
        found
    }
}

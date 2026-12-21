use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OsCapabilities {
    pub os_name: String,
    pub build_number: u32,
    pub windows_11_or_newer: bool,
    pub windows_10_or_newer: bool,
    pub mica_supported: bool,
    pub capture_exclusion_supported: bool,
    pub capture_exclusion_active: bool,
    pub hello_hardware_note: String,
    pub notice: String,
}

static CAPTURE_ACTIVE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

pub fn set_capture_exclusion_active(active: bool) {
    CAPTURE_ACTIVE.store(active, std::sync::atomic::Ordering::SeqCst);
}

pub fn capabilities() -> OsCapabilities {
    let build = windows_build();
    let win11 = build >= 22000;
    let win10 = build >= 10240;
    let capture = build >= 19041;
    let mut notice = String::new();
    if !win11 {
        notice.push_str(
            "This PC is not Windows 11. Mica/Windows 11 visuals are disabled. Strongbox still runs on Windows 10 build 19045 and this Windows build. Stolen-laptop protection does not depend on BitLocker.",
        );
    }
    if !capture {
        if !notice.is_empty() {
            notice.push(' ');
        }
        notice.push_str("Screenshot blocking needs Windows 10 build 19041 or later. Capture exclusion is off on this build.");
    }
    OsCapabilities {
        os_name: os_name(build),
        build_number: build,
        windows_11_or_newer: win11,
        windows_10_or_newer: win10,
        mica_supported: win11,
        capture_exclusion_supported: capture,
        capture_exclusion_active: CAPTURE_ACTIVE.load(std::sync::atomic::Ordering::SeqCst),
        hello_hardware_note: "Windows Hello is used only when the PC reports it available. A PIN or biometric is never used as an encryption key.".into(),
        notice,
    }
}

pub fn windows_build() -> u32 {
    #[cfg(windows)]
    {
        windows_build_impl()
    }
    #[cfg(not(windows))]
    {
        0
    }
}

fn os_name(build: u32) -> String {
    if build >= 22000 {
        format!("Windows 11 (build {build})")
    } else if build >= 10240 {
        format!("Windows 10 or Server (build {build})")
    } else {
        format!("Windows build {build}")
    }
}

#[cfg(windows)]
fn windows_build_impl() -> u32 {
    use windows::Win32::System::SystemInformation::OSVERSIONINFOW;

    #[link(name = "ntdll")]
    extern "system" {
        fn RtlGetVersion(info: *mut OSVERSIONINFOW) -> i32;
    }

    unsafe {
        let mut info = OSVERSIONINFOW {
            dwOSVersionInfoSize: std::mem::size_of::<OSVERSIONINFOW>() as u32,
            ..Default::default()
        };
        if RtlGetVersion(&mut info) == 0 {
            info.dwBuildNumber
        } else {
            0
        }
    }
}

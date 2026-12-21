/// Detect workstation lock and sleep so the vault can auto-lock.
pub fn workstation_locked() -> bool {
    #[cfg(windows)]
    {
        windows_session::input_desktop_unavailable()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

pub fn sleep_gap_detected(prev_tick_ms: u64, prev_wall_ms: u64, tick_ms: u64, wall_ms: u64) -> bool {
    let tick_delta = tick_ms.saturating_sub(prev_tick_ms);
    let wall_delta = wall_ms.saturating_sub(prev_wall_ms);
    wall_delta > tick_delta.saturating_add(15_000)
}

pub fn now_tick_ms() -> u64 {
    #[cfg(windows)]
    {
        unsafe { windows::Win32::System::SystemInformation::GetTickCount64() }
    }
    #[cfg(not(windows))]
    {
        0
    }
}

pub fn now_wall_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_millis() as u64
}

#[cfg(windows)]
mod windows_session {
    use windows::Win32::System::StationsAndDesktops::{CloseDesktop, OpenInputDesktop, DESKTOP_CONTROL_FLAGS};

    pub fn input_desktop_unavailable() -> bool {
        unsafe {
            match OpenInputDesktop(DESKTOP_CONTROL_FLAGS(0), false, windows::Win32::System::StationsAndDesktops::DESKTOP_ACCESS_FLAGS(0x0100)) {
                Ok(desk) => {
                    let _ = CloseDesktop(desk);
                    false
                }
                Err(_) => true,
            }
        }
    }
}

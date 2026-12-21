pub const WM_POWERBROADCAST: u32 = 0x0218;
pub const PBT_APMSUSPEND: usize = 0x0004;
pub const WM_WTSSESSION_CHANGE: u32 = 0x02B1;
pub const WTS_SESSION_LOCK: usize = 0x7;

pub fn should_lock_for_power_event(msg: u32, wparam: usize) -> bool {
    msg == WM_POWERBROADCAST && wparam == PBT_APMSUSPEND
}

pub fn should_lock_for_session_event(msg: u32, wparam: usize) -> bool {
    msg == WM_WTSSESSION_CHANGE && wparam == WTS_SESSION_LOCK
}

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

pub fn start_lock_listener<F>(on_lock: F)
where
    F: Fn() + Send + Sync + 'static,
{
    #[cfg(windows)]
    {
        std::thread::spawn(move || {
            if let Err(err) = windows_session::run_message_loop(on_lock) {
                eprintln!("Strongbox lock listener stopped: {err}");
            }
        });
    }
    #[cfg(not(windows))]
    {
        let _ = on_lock;
    }
}

#[cfg(windows)]
mod windows_session {
    use super::*;
    use windows::core::w;
    use windows::Win32::Foundation::{HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::RemoteDesktop::{
        WTSRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION,
    };
    use windows::Win32::System::StationsAndDesktops::{CloseDesktop, OpenInputDesktop, DESKTOP_CONTROL_FLAGS};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DispatchMessageW, GetMessageW, RegisterClassW,
        TranslateMessage, CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, HWND_MESSAGE, MSG, WNDCLASSW,
        WINDOW_EX_STYLE, WS_OVERLAPPED,
    };

    static LOCK_CB: std::sync::OnceLock<Box<dyn Fn() + Send + Sync>> = std::sync::OnceLock::new();

    unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if should_lock_for_power_event(msg, wparam.0) || should_lock_for_session_event(msg, wparam.0) {
            if let Some(cb) = LOCK_CB.get() {
                cb();
            }
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }

    pub fn run_message_loop<F>(on_lock: F) -> Result<(), String>
    where
        F: Fn() + Send + Sync + 'static,
    {
        unsafe {
            let _ = LOCK_CB.set(Box::new(on_lock));
            let instance = GetModuleHandleW(None).map_err(|e| e.to_string())?;
            let class = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(wndproc),
                hInstance: instance.into(),
                lpszClassName: w!("StrongboxLockListener"),
                ..Default::default()
            };
            RegisterClassW(&class);
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("StrongboxLockListener"),
                w!("StrongboxLockListener"),
                WS_OVERLAPPED,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                CW_USEDEFAULT,
                HWND_MESSAGE,
                None,
                instance,
                None,
            )
            .map_err(|e| e.to_string())?;
            WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION).map_err(|e| e.to_string())?;
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).into() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        Ok(())
    }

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

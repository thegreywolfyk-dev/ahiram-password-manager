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

/// Counts only while the PC is awake.
pub fn now_tick_ms() -> u64 {
    #[cfg(windows)]
    {
        let mut units_of_100_ns = 0u64;
        let _ = unsafe { windows::Win32::System::WindowsProgramming::QueryUnbiasedInterruptTime(&mut units_of_100_ns) };
        units_of_100_ns / 10_000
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
    F: Fn(bool) + Send + Sync + 'static,
{
    #[cfg(windows)]
    {
        std::thread::spawn(move || {
            if let Err(err) = windows_session::run_message_loop(on_lock) {
                eprintln!("Ahiram lock listener stopped: {err}");
            }
        });
    }
    #[cfg(not(windows))]
    {
        let _ = on_lock;
    }
}

pub fn stop_lock_listener() {
    #[cfg(windows)]
    {
        windows_session::stop_message_loop();
    }
}

pub fn suspend_resume_registered() -> bool {
    #[cfg(windows)]
    {
        windows_session::suspend_resume_registered()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

pub fn post_suspend_message_for_tests() -> bool {
    #[cfg(windows)]
    {
        windows_session::post_suspend_message()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

pub fn post_session_lock_message_for_tests() -> bool {
    #[cfg(windows)]
    {
        windows_session::post_session_lock_message()
    }
    #[cfg(not(windows))]
    {
        false
    }
}

#[cfg(windows)]
mod windows_session {
    use super::*;
    use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
    use windows::core::w;
    use windows::Win32::Foundation::{HANDLE, HWND, LPARAM, LRESULT, WPARAM};
    use windows::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows::Win32::System::Power::{
        RegisterSuspendResumeNotification, UnregisterSuspendResumeNotification, HPOWERNOTIFY,
    };
    use windows::Win32::System::RemoteDesktop::{
        WTSRegisterSessionNotification, WTSUnRegisterSessionNotification, NOTIFY_FOR_THIS_SESSION,
    };
    use windows::Win32::System::StationsAndDesktops::{CloseDesktop, OpenInputDesktop, DESKTOP_CONTROL_FLAGS};
    use windows::Win32::UI::WindowsAndMessaging::{
        CreateWindowExW, DefWindowProcW, DestroyWindow, DispatchMessageW, GetMessageW, PostMessageW,
        RegisterClassW, TranslateMessage, CS_HREDRAW, CS_VREDRAW, CW_USEDEFAULT, DEVICE_NOTIFY_WINDOW_HANDLE,
        HWND_MESSAGE, MSG, WM_QUIT, WNDCLASSW, WINDOW_EX_STYLE, WS_OVERLAPPED,
    };

    static LOCK_CB: std::sync::OnceLock<Box<dyn Fn(bool) + Send + Sync>> = std::sync::OnceLock::new();
    static LISTENER_HWND: AtomicIsize = AtomicIsize::new(0);
    static POWER_NOTIFY: AtomicIsize = AtomicIsize::new(0);
    static REGISTERED: AtomicBool = AtomicBool::new(false);

    unsafe extern "system" fn wndproc(hwnd: HWND, msg: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        // True when the PC goes to sleep, false when only the screen is locked.
        let sleeping = should_lock_for_power_event(msg, wparam.0);
        if sleeping || should_lock_for_session_event(msg, wparam.0) {
            if let Some(cb) = LOCK_CB.get() {
                cb(sleeping);
            }
        }
        DefWindowProcW(hwnd, msg, wparam, lparam)
    }

    pub fn run_message_loop<F>(on_lock: F) -> Result<(), String>
    where
        F: Fn(bool) + Send + Sync + 'static,
    {
        unsafe {
            let _ = LOCK_CB.set(Box::new(on_lock));
            let instance = GetModuleHandleW(None).map_err(|e| e.to_string())?;
            let class = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(wndproc),
                hInstance: instance.into(),
                lpszClassName: w!("AhiramLockListener"),
                ..Default::default()
            };
            RegisterClassW(&class);
            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                w!("AhiramLockListener"),
                w!("AhiramLockListener"),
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
            LISTENER_HWND.store(hwnd.0 as isize, Ordering::SeqCst);
            WTSRegisterSessionNotification(hwnd, NOTIFY_FOR_THIS_SESSION).map_err(|e| e.to_string())?;
            let notify = RegisterSuspendResumeNotification(HANDLE(hwnd.0), DEVICE_NOTIFY_WINDOW_HANDLE)
                .map_err(|e| e.to_string())?;
            POWER_NOTIFY.store(notify.0 as isize, Ordering::SeqCst);
            REGISTERED.store(true, Ordering::SeqCst);
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).into() {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            unregister(hwnd);
        }
        Ok(())
    }

    pub fn stop_message_loop() {
        let hwnd = LISTENER_HWND.load(Ordering::SeqCst);
        if hwnd != 0 {
            unsafe {
                let _ = PostMessageW(HWND(hwnd as _), WM_QUIT, WPARAM(0), LPARAM(0));
            }
        }
    }

    pub fn suspend_resume_registered() -> bool {
        REGISTERED.load(Ordering::SeqCst)
    }

    pub fn post_suspend_message() -> bool {
        post_to_listener(WM_POWERBROADCAST, PBT_APMSUSPEND)
    }

    pub fn post_session_lock_message() -> bool {
        post_to_listener(WM_WTSSESSION_CHANGE, WTS_SESSION_LOCK)
    }

    fn post_to_listener(msg: u32, wparam: usize) -> bool {
        let hwnd = LISTENER_HWND.load(Ordering::SeqCst);
        if hwnd == 0 {
            return false;
        }
        unsafe { PostMessageW(HWND(hwnd as _), msg, WPARAM(wparam), LPARAM(0)).is_ok() }
    }

    unsafe fn unregister(hwnd: HWND) {
        REGISTERED.store(false, Ordering::SeqCst);
        let notify = POWER_NOTIFY.swap(0, Ordering::SeqCst);
        if notify != 0 {
            let _ = UnregisterSuspendResumeNotification(HPOWERNOTIFY(notify as _));
        }
        let _ = WTSUnRegisterSessionNotification(hwnd);
        let _ = DestroyWindow(hwnd);
        LISTENER_HWND.store(0, Ordering::SeqCst);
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

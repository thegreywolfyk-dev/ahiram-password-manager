//! Keeps crash reports on this PC. Windows and the web engine would otherwise offer a picture of this
//! program's memory to Microsoft after a crash, and that memory can hold an open password.

/// Before anything else in the app starts.
#[cfg(windows)]
pub fn keep_private() {
    use windows::core::HSTRING;
    use windows::Win32::System::ErrorReporting::{WerAddExcludedApplication, WerSetFlags, WER_FAULT_REPORTING_FLAG_NOHEAP};

    // These let another program open a door into the window, or swap the web engine. The app tests need them.
    #[cfg(not(debug_assertions))]
    for (name, _) in std::env::vars_os() {
        if name.to_string_lossy().to_ascii_uppercase().starts_with("WEBVIEW2_") {
            std::env::remove_var(name);
        }
    }
    unsafe {
        let _ = WerSetFlags(WER_FAULT_REPORTING_FLAG_NOHEAP);
        // A trial build must not change a setting of this Windows user.
        if !cfg!(debug_assertions) {
            if let Some(name) = std::env::current_exe().ok().as_deref().and_then(|exe| exe.file_name()) {
                let _ = WerAddExcludedApplication(&HSTRING::from(name), false);
            }
        }
    }
}

#[cfg(not(windows))]
pub fn keep_private() {}

/// The web engine for every window of the app, told not to send its crash reports to Microsoft.
#[cfg(windows)]
#[derive(Clone)]
pub struct WebEngine(webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment);

// Made on the main thread and used there. Other threads only pass it on, as Tauri itself does.
#[cfg(windows)]
unsafe impl Send for WebEngine {}
#[cfg(windows)]
unsafe impl Sync for WebEngine {}

#[cfg(windows)]
impl WebEngine {
    /// `folder` must be the one Tauri uses, because windows with the same folder share one engine.
    /// Only on the main thread.
    pub fn start(folder: &std::path::Path) -> Result<Self, Box<dyn std::error::Error>> {
        use webview2_com::Microsoft::Web::WebView2::Win32::{CreateCoreWebView2EnvironmentWithOptions, ICoreWebView2EnvironmentOptions};
        use webview2_com::{CoreWebView2EnvironmentOptions, CreateCoreWebView2EnvironmentCompletedHandler};
        use windows_core::{HSTRING, PCWSTR};

        // The web engine needs this thread set up first. The window does the same, but only later. A second time is harmless.
        unsafe { windows::Win32::System::Ole::OleInitialize(None) }?;
        std::fs::create_dir_all(folder)?;
        // Reports that an earlier version left behind.
        if let Ok(old) = std::fs::read_dir(folder.join("EBWebView").join("Crashpad").join("reports")) {
            for file in old.flatten() {
                let _ = std::fs::remove_file(file.path());
            }
        }
        let options = CoreWebView2EnvironmentOptions::default();
        let (done, made) = std::sync::mpsc::channel();
        unsafe {
            // The same words that Tauri gives by default.
            options.set_additional_browser_arguments("--disable-features=msWebOOUI,msPdfOOUI,msSmartScreenProtection".into());
            options.set_is_custom_crash_reporting_enabled(true);
            CreateCoreWebView2EnvironmentWithOptions(
                PCWSTR::null(),
                &HSTRING::from(folder),
                &ICoreWebView2EnvironmentOptions::from(options),
                &CreateCoreWebView2EnvironmentCompletedHandler::create(Box::new(move |result, engine| {
                    let _ = done.send(result.map(|()| engine));
                    Ok(())
                })),
            )?;
        }
        let engine = webview2_com::wait_with_pump(made)??;
        Ok(Self(engine.ok_or("Windows could not start its web engine")?))
    }

    pub fn environment(&self) -> webview2_com::Microsoft::Web::WebView2::Win32::ICoreWebView2Environment {
        self.0.clone()
    }
}

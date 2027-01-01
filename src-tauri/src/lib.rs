pub mod backup;
pub mod browser;
pub mod assistant;
pub mod clipboard;
pub mod codes;
pub mod commands;
pub mod config;
pub mod chip;
pub mod crypto;
pub mod db;
pub mod emergency_kit;
pub mod error;
pub mod export;
pub mod files;
pub mod generator;
pub mod header;
pub mod hello;
pub mod dpapi;
pub mod import;
pub mod migrate;
pub mod memprotect;
pub mod models;
pub mod osinfo;
pub mod password_strength;
pub mod paths;
pub mod reports;
pub mod session;
pub mod sites;
pub mod stick;
pub mod totp;
pub mod vault;
pub mod watchtower;
pub mod wordlist;

use std::sync::Arc;

use tauri::tray::{MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, LogicalSize, Manager, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::commands::{
    handle_second_instance, protect_window_from_capture, register_shortcut, show_main_window, spawn_autolock, spawn_stick_watch,
    AppState,
};
use crate::browser::Tell;
use crate::vault::open_default;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    crate::reports::keep_private();
    tauri::Builder::default()
        // Must stay first. A second copy of the app exits here, before it can touch the vault.
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            handle_second_instance(app);
        }))
        // Plugins start in order, so the vault folder is opened, moved and repaired only
        // by the one copy that keeps running, and before any window exists.
        .plugin(
            tauri::plugin::Builder::<tauri::Wry, ()>::new("vault")
                .setup(|app, _| {
                    app.manage(AppState { vault: Arc::new(open_default()?) });
                    Ok(())
                })
                .build(),
        )
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state == ShortcutState::Pressed {
                        show_main_window(app);
                        let _ = app.emit("open-quick-search", ());
                    }
                })
                .build(),
        )
        .setup(|app| {
            open_main_window(app)?;
            let vault_for_setup = app.state::<AppState>().vault.clone();
            spawn_autolock(app.handle().clone(), vault_for_setup.clone());
            spawn_stick_watch(app.handle().clone(), vault_for_setup.clone());
            let vault_for_power = vault_for_setup.clone();
            let app_for_power = app.handle().clone();
            crate::session::start_lock_listener(move |sleeping| {
                let mut vault = vault_for_power.lock();
                if sleeping {
                    vault.lock();
                } else {
                    vault.rest();
                }
                drop(vault);
                let _ = app_for_power.emit("vault-locked", ());
            });
            let app_for_chrome = app.handle().clone();
            let browser = Arc::new(crate::browser::Browser::new(vault_for_setup.clone(), move |tell| match tell {
                Tell::Window => show_main_window(&app_for_chrome),
                Tell::Asks => {
                    show_main_window(&app_for_chrome);
                    let _ = app_for_chrome.emit("assistant-asks", ());
                }
                Tell::Notice(words) => show_notice(&app_for_chrome, &words),
            }));
            app.manage(browser.clone());
            let data_dir = vault_for_setup.lock().data_dir.clone();
            if let Err(err) = crate::browser::refresh_link(&data_dir) {
                eprintln!("The Chrome link could not be updated: {err}");
            }
            crate::browser::start(browser);
            protect_window_from_capture(app.handle());
            fit_main_window_to_work_area(app.handle());

            // No Windows menu here: any click opens the window. Lock and Quit are inside the app.
            let mut tray = TrayIconBuilder::new().on_tray_icon_event(|tray, event| {
                if let TrayIconEvent::Click { button_state: MouseButtonState::Up, .. } = event {
                    show_main_window(tray.app_handle());
                }
            });
            if let Some(icon) = app.default_window_icon() {
                tray = tray.icon(icon.clone());
            }
            tray.build(app)?;

            let shortcut = vault_for_setup
                .lock()
                .settings()
                .map(|s| s.quick_search_shortcut)
                .unwrap_or_else(|_| "Ctrl+Shift+Space".into());
            register_shortcut(app.handle(), &shortcut);
            let _ = app.global_shortcut();
            Ok(())
        })
        .on_window_event(|window, event| {
            if window.label() != "main" {
                return; // the small notice
            }
            if let WindowEvent::CloseRequested { api, .. } = event {
                // X keeps the app ready for its shortcut, but never leaves the vault open behind it.
                api.prevent_close();
                let _ = window.hide();
                window.state::<AppState>().vault.lock().rest();
                let _ = window.emit("vault-locked", ());
            }
        })
        .invoke_handler(|invoke| {
            // Only the main window may ask the app for anything. The small notice just shows a line of text.
            if invoke.message.webview_ref().label() != "main" {
                invoke.resolver.reject("Not from this window");
                return true;
            }
            let commands: fn(tauri::ipc::Invoke<tauri::Wry>) -> bool = tauri::generate_handler![
            commands::vault_status,
            commands::create_vault,
            commands::unlock_vault,
            commands::lock_vault,
            commands::hello_status,
            commands::hello_turn_on,
            commands::hello_turn_off,
            commands::hello_unlock,
            commands::stick_status,
            commands::stick_turn_on,
            commands::stick_turn_off,
            commands::stick_unlock,
            commands::stick_list,
            commands::touch_activity,
            commands::stored_secret_key_available,
            commands::list_items,
            commands::list_tags,
            commands::get_item_detail,
            commands::get_item_for_edit,
            commands::save_item_edit,
            commands::reveal_secret,
            commands::copy_secret_to_clipboard,
            commands::delete_item,
            commands::list_trash,
            commands::restore_item,
            commands::toggle_favorite,
            commands::set_group,
            commands::generate_secret,
            commands::generate_diceware,
            commands::password_strength,
            commands::totp_code,
            commands::copy_generated_secret,
            commands::preview_import,
            commands::commit_import,
            commands::delete_import_csv,
            commands::read_codes_file,
            commands::delete_codes_file,
            commands::change_master_password,
            commands::watchtower_report,
            commands::get_settings,
            commands::update_settings,
            commands::create_backup,
            commands::create_secondary_backup,
            commands::list_backups,
            commands::backup_health,
            commands::refresh_backups_after_password_change,
            commands::restore_from_backup,
            commands::export_encrypted,
            commands::export_plaintext_csv,
            commands::save_emergency_kit,
            commands::view_emergency_kit,
            commands::emergency_kit_cloud_warning,
            commands::delete_emergency_kit,
            commands::seed_demo_items,
            commands::preview_sample_import,
            commands::open_emergency_kit,
            commands::list_folder,
            commands::path_kind,
            commands::quit_app,
            commands::chrome_status,
            commands::connect_chrome,
            commands::disconnect_chrome,
            commands::assistant_settings,
            commands::set_assistant,
            commands::set_assistant_where,
            commands::set_away,
            commands::assistant_activity,
            commands::assistant_request,
            commands::assistant_answer,
            ];
            commands(invoke)
        })
        .build(tauri::generate_context!())
        .expect("error while running Ahiram")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit) {
                if let Some(state) = app.try_state::<AppState>() {
                    crate::vault::prepare_for_exit(&state.vault);
                }
                crate::session::stop_lock_listener();
            }
        });
}

/// The window stays on Ahiram's own pages, so nothing in it can carry data to an address on the internet.
pub fn own_page(url: &url::Url) -> bool {
    match url.scheme() {
        "http" | "https" => matches!(url.host_str(), Some("tauri.localhost")) || (cfg!(debug_assertions) && url.host_str() == Some("localhost")),
        scheme => matches!(scheme, "tauri" | "about"),
    }
}

fn open_main_window(app: &mut tauri::App) -> Result<(), Box<dyn std::error::Error>> {
    let config = app.config().app.windows.iter().find(|w| w.label == "main").ok_or("The window has no settings")?.clone();
    #[allow(unused_mut)]
    let mut window = tauri::WebviewWindowBuilder::from_config(app.handle(), &config)?.on_navigation(own_page);
    #[cfg(windows)]
    {
        let engine = crate::reports::WebEngine::start(&app.path().app_local_data_dir()?)?;
        window = window.with_environment(engine.environment());
        app.manage(engine);
    }
    window.build()?;
    Ok(())
}

/// A small note in the corner of the screen, for a few seconds. It is a window of our own, not a Windows
/// notification, and the app doesn't answer it (see invoke_handler).
fn show_notice(app: &tauri::AppHandle, words: &str) {
    static COUNT: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let label = format!("notice-{}", COUNT.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
    let page: String = url::form_urlencoded::byte_serialize(words.as_bytes()).collect();
    let app = app.clone();
    std::thread::spawn(move || {
        let (width, height) = (360.0, 88.0);
        let corner = app.primary_monitor().ok().flatten().map(|screen| {
            let (scale, work) = (screen.scale_factor(), screen.work_area());
            let right = (work.position.x as f64 + work.size.width as f64) / scale;
            let bottom = (work.position.y as f64 + work.size.height as f64) / scale;
            (right - width - 16.0, bottom - height - 16.0)
        });
        let (x, y) = corner.unwrap_or((40.0, 40.0));
        #[allow(unused_mut)]
        let mut note = tauri::WebviewWindowBuilder::new(&app, &label, tauri::WebviewUrl::App(format!("index.html#notice={page}").into()))
            .title("Ahiram")
            .decorations(false)
            .resizable(false)
            .always_on_top(true)
            .skip_taskbar(true)
            .focused(false)
            .inner_size(width, height)
            .position(x, y)
            .on_navigation(own_page);
        #[cfg(windows)]
        if let Some(engine) = app.try_state::<crate::reports::WebEngine>() {
            note = note.with_environment(engine.environment());
        }
        if let Ok(window) = note.build() {
            std::thread::sleep(std::time::Duration::from_secs(8));
            let _ = window.destroy();
        }
    });
}

fn fit_main_window_to_work_area(app: &tauri::AppHandle) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let Ok(Some(monitor)) = window.current_monitor() else {
        return;
    };
    let scale = monitor.scale_factor().max(0.1);
    let work = monitor.work_area();
    let work_width = work.size.width as f64 / scale;
    let work_height = work.size.height as f64 / scale;
    let Ok(inner) = window.inner_size() else {
        return;
    };
    let logical_width = inner.width as f64 / scale;
    let logical_height = inner.height as f64 / scale;
    let (min_width, min_height) = crate::config::fitted_min_window_size(work_width, work_height);
    let _ = window.set_min_size(Some(LogicalSize::new(min_width, min_height)));
    let (width, height) = crate::config::fitted_window_size(logical_width, logical_height, work_width, work_height);
    if (width - logical_width).abs() > 0.5 || (height - logical_height).abs() > 0.5 {
        let _ = window.set_size(LogicalSize::new(width, height));
        let _ = window.center();
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_window_never_leaves_its_own_pages() {
        let own = |address: &str| super::own_page(&url::Url::parse(address).unwrap());
        assert!(own("http://tauri.localhost/index.html#notice=x") && own("about:blank"));
        for other in ["https://example.com/?secret=x", "http://tauri.localhost.evil.test", "file:///C:/x.html", "data:text/html,x"] {
            assert!(!own(other), "{other}");
        }
    }
}

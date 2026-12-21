pub mod backup;
pub mod clipboard;
pub mod commands;
pub mod config;
pub mod crypto;
pub mod db;
pub mod emergency_kit;
pub mod error;
pub mod export;
pub mod generator;
pub mod header;
pub mod dpapi;
pub mod import;
pub mod migrate;
pub mod memprotect;
pub mod models;
pub mod osinfo;
pub mod password_strength;
pub mod paths;
pub mod session;
pub mod totp;
pub mod vault;
pub mod watchtower;
pub mod wordlist;

use std::sync::Arc;

use tauri::menu::{Menu, MenuItem};
use tauri::tray::{MouseButton, MouseButtonState, TrayIconBuilder, TrayIconEvent};
use tauri::{Emitter, LogicalSize, Manager, WindowEvent};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, ShortcutState};

use crate::commands::{
    handle_second_instance, protect_window_from_capture, register_shortcut, show_main_window, spawn_autolock,
    AppState,
};
use crate::vault::open_default;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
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
        .plugin(tauri_plugin_dialog::init())
        .plugin(
            tauri_plugin_global_shortcut::Builder::new()
                .with_handler(|app, _shortcut, event| {
                    if event.state == ShortcutState::Pressed {
                        show_main_window(app);
                    }
                })
                .build(),
        )
        .setup(|app| {
            let vault_for_setup = app.state::<AppState>().vault.clone();
            spawn_autolock(app.handle().clone(), vault_for_setup.clone());
            let vault_for_power = vault_for_setup.clone();
            let app_for_power = app.handle().clone();
            crate::session::start_lock_listener(move || {
                vault_for_power.lock().lock();
                let _ = app_for_power.emit("vault-locked", ());
            });
            protect_window_from_capture(app.handle());
            fit_main_window_to_work_area(app.handle());

            let show = MenuItem::with_id(app, "show", "Open Strongbox", true, None::<&str>)?;
            let lock = MenuItem::with_id(app, "lock", "Lock vault", true, None::<&str>)?;
            let quit = MenuItem::with_id(app, "quit", "Quit", true, None::<&str>)?;
            let menu = Menu::with_items(app, &[&show, &lock, &quit])?;

            let vault_for_tray = vault_for_setup.clone();
            let _tray = TrayIconBuilder::new()
                .menu(&menu)
                .tooltip("Strongbox")
                .on_menu_event(move |app, event| match event.id.as_ref() {
                    "show" => show_main_window(app),
                    "lock" => {
                        vault_for_tray.lock().lock();
                        let _ = app.emit("vault-locked", ());
                        show_main_window(app);
                    }
                    "quit" => {
                        crate::vault::prepare_for_exit(&vault_for_tray);
                        app.exit(0);
                    }
                    _ => {}
                })
                .on_tray_icon_event(|tray, event| {
                    if let TrayIconEvent::Click {
                        button: MouseButton::Left,
                        button_state: MouseButtonState::Up,
                        ..
                    } = event
                    {
                        show_main_window(tray.app_handle());
                    }
                })
                .build(app)?;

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
            if let WindowEvent::CloseRequested { api, .. } = event {
                api.prevent_close();
                let _ = window.hide();
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::vault_status,
            commands::create_vault,
            commands::unlock_vault,
            commands::lock_vault,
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
            commands::generate_secret,
            commands::generate_diceware,
            commands::password_strength,
            commands::totp_code,
            commands::copy_generated_secret,
            commands::preview_import,
            commands::commit_import,
            commands::delete_import_csv,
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
        ])
        .build(tauri::generate_context!())
        .expect("error while running Strongbox")
        .run(|app, event| {
            if matches!(event, tauri::RunEvent::ExitRequested { .. } | tauri::RunEvent::Exit) {
                if let Some(state) = app.try_state::<AppState>() {
                    crate::vault::prepare_for_exit(&state.vault);
                }
                crate::session::stop_lock_listener();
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

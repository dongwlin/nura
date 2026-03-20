pub mod commands;
pub mod db;
pub mod domain;
pub mod services;
pub mod state;
pub mod utils;

use commands::settings::sync_autostart_setting_mirror;
use db::DatabaseContext;
use services::{
    reminder_service::{MAIN_WINDOW_LABEL, REMINDER_WINDOW_LABEL},
    ServiceRegistry,
};
use state::app_state::AppState;
use tauri::{AppHandle, Manager, RunEvent, WebviewUrl, WebviewWindowBuilder, WindowEvent};
use tauri_plugin_autostart::MacosLauncher;
use utils::system_clock;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .on_window_event(|window, event| {
            let WindowEvent::CloseRequested { api, .. } = event else {
                return;
            };

            if window.label() != MAIN_WINDOW_LABEL {
                return;
            }

            let Some(app_state) = window.app_handle().try_state::<AppState>() else {
                eprintln!("failed to access app state while handling main window close");
                return;
            };

            if !app_state
                .services()
                .tray()
                .should_hide_main_window_on_close()
            {
                return;
            }

            api.prevent_close();

            if let Err(error) = window.hide() {
                eprintln!("failed to hide main window to tray: {error}");
            }
        })
        .invoke_handler(tauri::generate_handler![
            commands::desktop::get_active_reminder,
            commands::desktop::clear_active_reminder,
            commands::desktop::show_main_window,
            commands::desktop::trigger_test_reminder,
            commands::settings::get_settings,
            commands::settings::update_settings,
            commands::settings::clear_all_data,
            commands::settings::clear_today_data,
            commands::reminder::log_water,
            commands::reminder::log_break,
            commands::reminder::snooze_reminder,
            commands::reminder::pause_all,
            commands::reminder::resume_all,
            commands::logs::get_recent_logs,
            commands::logs::get_recent_reminders,
            commands::stats::get_reminder_state,
            commands::stats::get_today_stats,
            commands::stats::get_week_stats,
        ])
        .setup(|app| {
            let clock = system_clock();
            let app_data_dir = app.path().app_data_dir()?;
            std::fs::create_dir_all(&app_data_dir)?;

            let database_path = app_data_dir.join("nura.db");
            let initialized_at = clock.now();
            let database = DatabaseContext::new(database_path, initialized_at)?;
            let services = ServiceRegistry::new(clock.clone());
            let app_state = AppState::new(clock, database, services);

            app.manage(app_state);

            WebviewWindowBuilder::new(
                app,
                REMINDER_WINDOW_LABEL,
                WebviewUrl::App("index.html".into()),
            )
            .title("提醒")
            .inner_size(420.0, 420.0)
            .resizable(false)
            .visible(false)
            .always_on_top(true)
            .build()?;

            Ok(())
        })
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_notification::init())
        .plugin(tauri_plugin_autostart::init(
            MacosLauncher::LaunchAgent,
            None,
        ))
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app_handle, event| {
            if let RunEvent::Ready = event {
                let Some(app_state) = app_handle.try_state::<AppState>() else {
                    eprintln!("failed to access app state for reminder scheduler startup");
                    return;
                };

                align_autostart_setting_on_ready(app_handle, app_state.inner());

                if let Err(error) = app_state.services().tray().initialize(app_handle) {
                    eprintln!("failed to initialize system tray: {error}");
                }

                if let Err(error) =
                    commands::reminder::initialize_startup_schedule_session(app_state.inner())
                {
                    eprintln!("failed to initialize reminder schedule session: {error}");
                }

                let scheduler = app_state.services().scheduler();
                scheduler.start(app_handle.clone(), app_state.inner().clone());
            }
        });
}

fn align_autostart_setting_on_ready<R: tauri::Runtime>(
    app_handle: &AppHandle<R>,
    app_state: &AppState,
) {
    if let Err(error) =
        sync_autostart_setting_mirror(app_state, app_handle, "handling app ready startup sync")
    {
        eprintln!("failed to align autostart setting on startup: {error}");
    }
}

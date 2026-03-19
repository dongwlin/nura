use std::sync::atomic::{AtomicBool, Ordering};

use tauri::{
    menu::{MenuBuilder, MenuEvent},
    tray::TrayIconBuilder,
    AppHandle, Manager, Runtime,
};

use crate::commands::{
    desktop::show_main_window_action,
    reminder::{handle_tray_log_action, handle_tray_pause_action},
};
use crate::domain::ReminderType;
use crate::state::app_state::AppState;

const TRAY_ID: &str = "main-tray";
const MENU_OPEN_MAIN: &str = "tray.open_main";
const MENU_LOG_WATER: &str = "tray.log_water";
const MENU_LOG_BREAK: &str = "tray.log_break";
const MENU_PAUSE_30: &str = "tray.pause_30";
const MENU_QUIT: &str = "tray.quit";
const TRAY_TOOLTIP: &str = "nura";
const TRAY_PAUSE_MINUTES: i64 = 30;

#[derive(Debug, Default)]
pub struct TrayService {
    initialized: AtomicBool,
    exit_requested: AtomicBool,
}

impl TrayService {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn initialize<R: Runtime>(&self, app: &AppHandle<R>) -> Result<(), String> {
        if self.initialized.swap(true, Ordering::AcqRel) {
            return Ok(());
        }

        let menu = MenuBuilder::new(app)
            .text(MENU_OPEN_MAIN, "打开主界面")
            .separator()
            .text(MENU_LOG_WATER, "记录喝水")
            .text(MENU_LOG_BREAK, "记录起身")
            .text(MENU_PAUSE_30, "暂停 30 分钟")
            .separator()
            .text(MENU_QUIT, "退出应用")
            .build()
            .map_err(|error| error.to_string())?;

        let mut tray_builder = TrayIconBuilder::with_id(TRAY_ID)
            .menu(&menu)
            .tooltip(TRAY_TOOLTIP)
            .show_menu_on_left_click(true)
            .on_menu_event(|app, event: MenuEvent| {
                let menu_id = event.id().as_ref().to_string();

                if let Err(error) = Self::handle_menu_action(app, &menu_id) {
                    eprintln!("failed to handle tray menu action `{menu_id}`: {error}");
                }
            });

        if let Some(icon) = app.default_window_icon().cloned() {
            tray_builder = tray_builder.icon(icon);
        }

        if let Err(error) = tray_builder.build(app) {
            self.initialized.store(false, Ordering::Release);
            return Err(error.to_string());
        }

        Ok(())
    }

    pub fn should_hide_main_window_on_close(&self) -> bool {
        self.initialized.load(Ordering::Acquire) && !self.exit_requested.load(Ordering::Acquire)
    }

    pub fn request_exit<R: Runtime>(&self, app: &AppHandle<R>) {
        self.exit_requested.store(true, Ordering::Release);
        app.exit(0);
    }

    fn handle_menu_action<R: Runtime>(app: &AppHandle<R>, menu_id: &str) -> Result<(), String> {
        match menu_id {
            MENU_OPEN_MAIN => show_main_window_action(app),
            MENU_LOG_WATER => handle_tray_log_action(app, ReminderType::Water).map(|_| ()),
            MENU_LOG_BREAK => handle_tray_log_action(app, ReminderType::Break).map(|_| ()),
            MENU_PAUSE_30 => handle_tray_pause_action(app, TRAY_PAUSE_MINUTES).map(|_| ()),
            MENU_QUIT => {
                let Some(app_state) = app.try_state::<AppState>() else {
                    return Err("app state is not available".to_string());
                };

                app_state.services().tray().request_exit(app);
                Ok(())
            }
            _ => Ok(()),
        }
    }
}

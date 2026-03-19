use tauri::{AppHandle, Manager, Runtime, State};

use crate::domain::ReminderType;
use crate::services::reminder_service::{
    ActiveReminderPayload, MAIN_WINDOW_LABEL, REMINDER_WINDOW_LABEL,
};
use crate::state::app_state::AppState;

#[tauri::command]
pub fn get_active_reminder(
    state: State<'_, AppState>,
) -> Result<Option<ActiveReminderPayload>, String> {
    Ok(state.services().reminder().active_reminder())
}

#[tauri::command]
pub fn clear_active_reminder(state: State<'_, AppState>) {
    state.services().reminder().clear_active_reminder();
}

#[tauri::command]
pub fn show_main_window(app: AppHandle) -> Result<(), String> {
    show_main_window_action(&app)
}

#[tauri::command]
pub fn trigger_test_reminder(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    if state.services().reminder().active_reminder().is_some() {
        return Err("当前已有待处理提醒，请先关闭后再测试。".to_string());
    }

    let reminder_sound_enabled = state
        .database()
        .with_connection(|connection, repositories| {
            repositories
                .settings()
                .get(connection)
                .map(|settings| settings.reminder_sound_enabled)
        })
        .map_err(|error| error.to_string())?;
    let services = state.services();
    let reminder_service = services.reminder();
    let sound_service = services.sound();

    reminder_service.present_test_reminder(
        &app,
        sound_service.as_ref(),
        ReminderType::Water,
        reminder_sound_enabled,
    );

    Ok(())
}

pub fn show_main_window_action<R: Runtime>(app: &AppHandle<R>) -> Result<(), String> {
    let Some(main_window) = app.get_webview_window(MAIN_WINDOW_LABEL) else {
        return Err("main window is not available".to_string());
    };

    if let Err(error) = main_window.show() {
        return Err(error.to_string());
    }

    if let Err(error) = main_window.set_focus() {
        return Err(error.to_string());
    }

    dismiss_active_reminder(app);

    Ok(())
}

pub fn dismiss_active_reminder<R: Runtime>(app: &AppHandle<R>) {
    if let Some(reminder_window) = app.get_webview_window(REMINDER_WINDOW_LABEL) {
        if let Err(error) = reminder_window.hide() {
            eprintln!("failed to hide reminder window while dismissing active reminder: {error}");
        }
    }

    let Some(app_state) = app.try_state::<AppState>() else {
        eprintln!("failed to access app state while dismissing active reminder");
        return;
    };

    app_state.services().reminder().clear_active_reminder();
}

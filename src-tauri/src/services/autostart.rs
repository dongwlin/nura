use tauri::{AppHandle, Runtime};
use tauri_plugin_autostart::ManagerExt;

#[derive(Debug, Default)]
pub struct AutostartService;

impl AutostartService {
    pub fn new() -> Self {
        Self
    }

    pub fn is_enabled<R: Runtime>(&self, app: &AppHandle<R>) -> Result<bool, String> {
        app.autolaunch()
            .is_enabled()
            .map_err(|error| error.to_string())
    }

    pub fn enable<R: Runtime>(&self, app: &AppHandle<R>) -> Result<(), String> {
        app.autolaunch().enable().map_err(|error| error.to_string())
    }

    pub fn disable<R: Runtime>(&self, app: &AppHandle<R>) -> Result<(), String> {
        app.autolaunch()
            .disable()
            .map_err(|error| error.to_string())
    }
}

use std::sync::Mutex;

use serde::Serialize;
use tauri::{AppHandle, Emitter, Manager, Runtime};

use crate::domain::ReminderType;
use crate::services::notification::NotificationService;
use crate::services::sound::SoundService;

pub const MAIN_WINDOW_LABEL: &str = "main";
pub const REMINDER_WINDOW_LABEL: &str = "reminder";
pub const ACTIVE_REMINDER_EVENT: &str = "reminder://active-changed";

#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ActiveReminderPayload {
    #[serde(rename = "type")]
    pub reminder_type: ReminderType,
    pub is_test: bool,
}

pub struct ReminderService {
    active_reminder: Mutex<Option<ActiveReminderPayload>>,
}

impl ReminderService {
    pub fn new() -> Self {
        Self {
            active_reminder: Mutex::new(None),
        }
    }

    pub fn active_reminder(&self) -> Option<ActiveReminderPayload> {
        match self.active_reminder.lock() {
            Ok(active_reminder) => active_reminder.clone(),
            Err(error) => {
                eprintln!("failed to access active reminder payload: {error}");
                None
            }
        }
    }

    pub fn present_due_reminder<R: Runtime>(
        &self,
        app: &AppHandle<R>,
        notification_service: &NotificationService,
        sound_service: &SoundService,
        reminder_type: ReminderType,
        sound_enabled: bool,
    ) {
        notification_service.show_due_reminder(app, reminder_type, sound_enabled);

        if sound_enabled {
            sound_service.play_due_reminder(app);
        }

        let payload = ActiveReminderPayload {
            reminder_type,
            is_test: false,
        };

        self.present_reminder_payload(app, payload);
    }

    pub fn present_test_reminder<R: Runtime>(
        &self,
        app: &AppHandle<R>,
        sound_service: &SoundService,
        reminder_type: ReminderType,
        sound_enabled: bool,
    ) {
        if sound_enabled {
            sound_service.play_due_reminder(app);
        }

        let payload = ActiveReminderPayload {
            reminder_type,
            is_test: true,
        };

        self.present_reminder_payload(app, payload);
    }

    fn present_reminder_payload<R: Runtime>(
        &self,
        app: &AppHandle<R>,
        payload: ActiveReminderPayload,
    ) {
        self.set_active_reminder(payload.clone());

        let Some(reminder_window) = app.get_webview_window(REMINDER_WINDOW_LABEL) else {
            eprintln!("failed to access reminder window for active reminder");
            return;
        };

        if let Err(error) = app.emit_to(REMINDER_WINDOW_LABEL, ACTIVE_REMINDER_EVENT, payload) {
            eprintln!("failed to emit active reminder payload: {error}");
        }

        if let Err(error) = reminder_window.show() {
            eprintln!("failed to show reminder window: {error}");
        }

        if let Err(error) = reminder_window.set_focus() {
            eprintln!("failed to focus reminder window: {error}");
        }
    }

    pub fn clear_active_reminder(&self) {
        if let Err(error) = self
            .active_reminder
            .lock()
            .map(|mut active_reminder| *active_reminder = None)
        {
            eprintln!("failed to clear active reminder payload: {error}");
        }
    }

    fn set_active_reminder(&self, payload: ActiveReminderPayload) {
        if let Err(error) = self
            .active_reminder
            .lock()
            .map(|mut active_reminder| *active_reminder = Some(payload))
        {
            eprintln!("failed to update active reminder payload: {error}");
        }
    }
}

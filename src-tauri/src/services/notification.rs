use tauri::{AppHandle, Runtime};
use tauri_plugin_notification::NotificationExt;

use crate::domain::ReminderType;
use crate::services::sound::resolve_reminder_sound_path;

pub(crate) const WATER_REMINDER_TITLE: &str = "喝水提醒";
pub(crate) const WATER_REMINDER_BODY: &str = "该喝水了，记得补充一点水分。";
pub(crate) const BREAK_REMINDER_TITLE: &str = "起身提醒";
pub(crate) const BREAK_REMINDER_BODY: &str = "该起身活动一下，放松肩颈和眼睛。";

#[derive(Debug, Default)]
pub struct NotificationService;

impl NotificationService {
    pub fn new() -> Self {
        Self
    }

    pub fn show_due_reminder<R: Runtime>(
        &self,
        app: &AppHandle<R>,
        reminder_type: ReminderType,
        sound_enabled: bool,
    ) {
        let (title, body) = notification_content(reminder_type);
        let builder = app.notification().builder().title(title).body(body);
        let builder = if sound_enabled {
            match resolve_reminder_sound_path(app) {
                Some(sound_path) => builder.sound(sound_path.to_string_lossy().into_owned()),
                None => builder,
            }
        } else {
            builder
        };

        if let Err(error) = builder.show() {
            eprintln!("failed to show {reminder_type} reminder notification: {error}");
        }
    }
}

pub(crate) fn notification_content(reminder_type: ReminderType) -> (&'static str, &'static str) {
    match reminder_type {
        ReminderType::Water => (WATER_REMINDER_TITLE, WATER_REMINDER_BODY),
        ReminderType::Break => (BREAK_REMINDER_TITLE, BREAK_REMINDER_BODY),
    }
}

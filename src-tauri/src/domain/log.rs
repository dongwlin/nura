use std::fmt::{self, Display, Formatter};

use serde::{Deserialize, Serialize};

use crate::domain::reminder::ReminderType;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogAction {
    Completed,
    Snoozed,
    Skipped,
    AutoReset,
}

impl LogAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Completed => "completed",
            Self::Snoozed => "snoozed",
            Self::Skipped => "skipped",
            Self::AutoReset => "auto_reset",
        }
    }
}

impl Display for LogAction {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LogSource {
    Manual,
    Tray,
    Notification,
    System,
    ReminderWindow,
}

impl LogSource {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Manual => "manual",
            Self::Tray => "tray",
            Self::Notification => "notification",
            Self::System => "system",
            Self::ReminderWindow => "reminder_window",
        }
    }
}

impl Display for LogSource {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReminderHistoryStatus {
    Shown,
    Acted,
    Expired,
}

impl ReminderHistoryStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Shown => "shown",
            Self::Acted => "acted",
            Self::Expired => "expired",
        }
    }
}

impl Display for ReminderHistoryStatus {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReminderHistoryAction {
    Completed,
    Snoozed,
    Ignored,
}

impl ReminderHistoryAction {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Completed => "completed",
            Self::Snoozed => "snoozed",
            Self::Ignored => "ignored",
        }
    }
}

impl Display for ReminderHistoryAction {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ActivityLogDto {
    pub id: i64,
    #[serde(rename = "type")]
    pub reminder_type: ReminderType,
    pub action: LogAction,
    pub source: LogSource,
    pub occurred_at: String,
    pub related_reminder_id: Option<i64>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReminderHistoryDto {
    pub id: i64,
    #[serde(rename = "type")]
    pub reminder_type: ReminderType,
    pub triggered_at: String,
    pub status: ReminderHistoryStatus,
    pub action_taken: Option<ReminderHistoryAction>,
    pub action_taken_at: Option<String>,
}

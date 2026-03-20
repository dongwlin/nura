use std::fmt::{self, Display, Formatter};

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ReminderType {
    Water,
    Break,
}

impl ReminderType {
    pub const ALL: [Self; 2] = [Self::Water, Self::Break];

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Water => "water",
            Self::Break => "break",
        }
    }
}

impl Display for ReminderType {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        formatter.write_str(self.as_str())
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReminderStateDto {
    #[serde(rename = "type")]
    pub reminder_type: ReminderType,
    pub last_completed_at: Option<String>,
    pub schedule_anchor_at: Option<String>,
    pub last_reminded_at: Option<String>,
    pub next_due_at: Option<String>,
    pub is_paused: bool,
    pub paused_until: Option<String>,
    pub last_snoozed_at: Option<String>,
    pub snooze_until: Option<String>,
    pub updated_at: String,
}

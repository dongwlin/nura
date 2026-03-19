use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsDto {
    pub water_interval_minutes: i64,
    pub break_interval_minutes: i64,
    pub water_enabled: bool,
    pub break_enabled: bool,
    pub quiet_hours_enabled: bool,
    pub quiet_start_time: String,
    pub quiet_end_time: String,
    pub idle_pause_enabled: bool,
    pub idle_threshold_minutes: i64,
    pub auto_start_enabled: bool,
    pub reminder_sound_enabled: bool,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSettingsInput {
    pub water_interval_minutes: i64,
    pub break_interval_minutes: i64,
    pub water_enabled: bool,
    pub break_enabled: bool,
    pub quiet_hours_enabled: bool,
    pub quiet_start_time: String,
    pub quiet_end_time: String,
    pub idle_pause_enabled: bool,
    pub idle_threshold_minutes: i64,
    pub auto_start_enabled: bool,
    pub reminder_sound_enabled: bool,
}

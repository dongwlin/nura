use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TodayStatsDto {
    pub water_completed_count: i64,
    pub break_completed_count: i64,
    pub total_completed_count: i64,
    pub snoozed_count: i64,
    pub average_response_seconds: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DailyTrendPointDto {
    pub date: String,
    pub water_completed_count: i64,
    pub break_completed_count: i64,
    pub total_completed_count: i64,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WeekStatsDto {
    pub water_completed_count: i64,
    pub break_completed_count: i64,
    pub total_completed_count: i64,
    pub snoozed_count: i64,
    pub average_response_seconds: Option<i64>,
    pub daily_trend: Vec<DailyTrendPointDto>,
}

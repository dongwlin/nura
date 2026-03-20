use std::io;

use rusqlite::{params, types::Type, Connection, OptionalExtension, Row};

use crate::domain::{
    ActivityLogDto, DailyTrendPointDto, LogAction, LogSource, ReminderHistoryAction,
    ReminderHistoryDto, ReminderHistoryStatus, ReminderStateDto, ReminderType, SettingsDto,
    UpdateSettingsInput,
};

#[derive(Debug, Default)]
pub struct RepositorySet {
    activity_logs: ActivityLogRepository,
    reminder_history: ReminderHistoryRepository,
    reminder_state: ReminderStateRepository,
    settings: SettingsRepository,
}

impl RepositorySet {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn activity_logs(&self) -> &ActivityLogRepository {
        &self.activity_logs
    }

    pub fn reminder_history(&self) -> &ReminderHistoryRepository {
        &self.reminder_history
    }

    pub fn reminder_state(&self) -> &ReminderStateRepository {
        &self.reminder_state
    }

    pub fn settings(&self) -> &SettingsRepository {
        &self.settings
    }
}

#[derive(Debug, Default)]
pub struct SettingsRepository;

impl SettingsRepository {
    pub fn get(&self, connection: &Connection) -> rusqlite::Result<SettingsDto> {
        connection.query_row(
            "SELECT
                water_interval_minutes,
                break_interval_minutes,
                water_enabled,
                break_enabled,
                quiet_hours_enabled,
                quiet_start_time,
                quiet_end_time,
                idle_pause_enabled,
                idle_threshold_minutes,
                auto_start_enabled,
                reminder_sound_enabled,
                created_at,
                updated_at
             FROM settings
             WHERE id = 1",
            [],
            map_settings_row,
        )
    }

    pub fn update(
        &self,
        connection: &Connection,
        input: &UpdateSettingsInput,
        updated_at_unix_seconds: i64,
    ) -> rusqlite::Result<SettingsDto> {
        let updated_rows = connection.execute(
            "UPDATE settings
             SET water_interval_minutes = ?1,
                 break_interval_minutes = ?2,
                 water_enabled = ?3,
                 break_enabled = ?4,
                 quiet_hours_enabled = ?5,
                 quiet_start_time = ?6,
                 quiet_end_time = ?7,
                 idle_pause_enabled = ?8,
                 idle_threshold_minutes = ?9,
                 auto_start_enabled = ?10,
                 reminder_sound_enabled = ?11,
                 updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', ?12, 'unixepoch')
             WHERE id = 1",
            params![
                input.water_interval_minutes,
                input.break_interval_minutes,
                input.water_enabled,
                input.break_enabled,
                input.quiet_hours_enabled,
                input.quiet_start_time.as_str(),
                input.quiet_end_time.as_str(),
                input.idle_pause_enabled,
                input.idle_threshold_minutes,
                input.auto_start_enabled,
                input.reminder_sound_enabled,
                updated_at_unix_seconds,
            ],
        )?;

        if updated_rows == 0 {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }

        self.get(connection)
    }

    pub fn update_auto_start_enabled(
        &self,
        connection: &Connection,
        auto_start_enabled: bool,
        updated_at_unix_seconds: i64,
    ) -> rusqlite::Result<SettingsDto> {
        let updated_rows = connection.execute(
            "UPDATE settings
             SET auto_start_enabled = ?1,
                 updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', ?2, 'unixepoch')
             WHERE id = 1",
            params![auto_start_enabled, updated_at_unix_seconds],
        )?;

        if updated_rows == 0 {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }

        self.get(connection)
    }
}

#[derive(Debug, Default)]
pub struct ActivityLogRepository;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NewActivityLog<'a> {
    pub reminder_type: ReminderType,
    pub action: LogAction,
    pub source: LogSource,
    pub occurred_at: &'a str,
    pub related_reminder_id: Option<i64>,
    pub note: Option<&'a str>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActivityLogRecord {
    pub id: i64,
    pub reminder_type: ReminderType,
    pub action: LogAction,
    pub source: LogSource,
    pub occurred_at: String,
    pub related_reminder_id: Option<i64>,
    pub note: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CompletionStatsRecord {
    pub water_completed_count: i64,
    pub break_completed_count: i64,
    pub total_completed_count: i64,
    pub snoozed_count: i64,
}

impl ActivityLogRepository {
    pub fn insert(
        &self,
        connection: &Connection,
        new_log: NewActivityLog<'_>,
    ) -> rusqlite::Result<ActivityLogRecord> {
        connection.execute(
            "INSERT INTO activity_logs (
                type,
                action,
                source,
                occurred_at,
                related_reminder_id,
                note
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
            params![
                new_log.reminder_type.as_str(),
                new_log.action.as_str(),
                new_log.source.as_str(),
                new_log.occurred_at,
                new_log.related_reminder_id,
                new_log.note,
            ],
        )?;

        self.get_by_id(connection, connection.last_insert_rowid())
    }

    pub fn list_recent(
        &self,
        connection: &Connection,
        limit: i64,
        offset: i64,
    ) -> rusqlite::Result<Vec<ActivityLogRecord>> {
        let mut statement = connection.prepare(
            "SELECT
                id,
                type,
                action,
                source,
                occurred_at,
                related_reminder_id,
                note
             FROM activity_logs
             ORDER BY occurred_at DESC, id DESC
             LIMIT ?1 OFFSET ?2",
        )?;
        let rows = statement.query_map(params![limit, offset], map_activity_log_row)?;

        rows.collect()
    }

    pub fn delete_all(&self, connection: &Connection) -> rusqlite::Result<usize> {
        connection.execute("DELETE FROM activity_logs", [])
    }

    pub fn delete_today(
        &self,
        connection: &Connection,
        now_unix_seconds: i64,
    ) -> rusqlite::Result<usize> {
        let (start_at, end_at) = local_day_window(connection, now_unix_seconds)?;

        connection.execute(
            "DELETE FROM activity_logs WHERE occurred_at >= ?1 AND occurred_at < ?2",
            params![start_at, end_at],
        )
    }

    pub fn today_summary(
        &self,
        connection: &Connection,
        now_unix_seconds: i64,
    ) -> rusqlite::Result<CompletionStatsRecord> {
        let (start_at, end_at) = local_day_window(connection, now_unix_seconds)?;

        self.summary_between(connection, &start_at, &end_at)
    }

    pub fn week_summary(
        &self,
        connection: &Connection,
        now_unix_seconds: i64,
    ) -> rusqlite::Result<CompletionStatsRecord> {
        let (start_at, end_at) = local_week_window(connection, now_unix_seconds)?;

        self.summary_between(connection, &start_at, &end_at)
    }

    pub fn recent_daily_trend(
        &self,
        connection: &Connection,
        now_unix_seconds: i64,
    ) -> rusqlite::Result<Vec<DailyTrendPointDto>> {
        let (start_at, end_at) = recent_local_days_window(connection, now_unix_seconds, 7)?;
        let mut statement = connection.prepare(
            "WITH RECURSIVE days(day_index, local_date) AS (
                SELECT 0, date(?1, 'unixepoch', 'localtime', '-6 days')
                UNION ALL
                SELECT day_index + 1, date(local_date, '+1 day')
                FROM days
                WHERE day_index < 6
            ),
            counts AS (
                SELECT
                    date(occurred_at, 'localtime') AS local_date,
                    SUM(CASE WHEN action = 'completed' AND type = 'water' THEN 1 ELSE 0 END) AS water_completed_count,
                    SUM(CASE WHEN action = 'completed' AND type = 'break' THEN 1 ELSE 0 END) AS break_completed_count,
                    SUM(CASE WHEN action = 'completed' THEN 1 ELSE 0 END) AS total_completed_count
                FROM activity_logs
                WHERE occurred_at >= ?2 AND occurred_at < ?3
                GROUP BY date(occurred_at, 'localtime')
            )
            SELECT
                days.local_date,
                COALESCE(counts.water_completed_count, 0),
                COALESCE(counts.break_completed_count, 0),
                COALESCE(counts.total_completed_count, 0)
            FROM days
            LEFT JOIN counts ON counts.local_date = days.local_date
            ORDER BY days.local_date ASC",
        )?;
        let rows = statement.query_map(
            params![now_unix_seconds, start_at, end_at],
            map_daily_trend_row,
        )?;

        rows.collect()
    }

    fn summary_between(
        &self,
        connection: &Connection,
        start_at: &str,
        end_at: &str,
    ) -> rusqlite::Result<CompletionStatsRecord> {
        connection.query_row(
            "SELECT
                COALESCE(SUM(CASE WHEN action = 'completed' AND type = 'water' THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN action = 'completed' AND type = 'break' THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN action = 'completed' THEN 1 ELSE 0 END), 0),
                COALESCE(SUM(CASE WHEN action = 'snoozed' THEN 1 ELSE 0 END), 0)
             FROM activity_logs
             WHERE occurred_at >= ?1 AND occurred_at < ?2",
            params![start_at, end_at],
            map_completion_stats_row,
        )
    }

    fn get_by_id(
        &self,
        connection: &Connection,
        log_id: i64,
    ) -> rusqlite::Result<ActivityLogRecord> {
        connection.query_row(
            "SELECT
                id,
                type,
                action,
                source,
                occurred_at,
                related_reminder_id,
                note
             FROM activity_logs
             WHERE id = ?1",
            [log_id],
            map_activity_log_row,
        )
    }
}

#[derive(Debug, Default)]
pub struct ReminderStateRepository;

impl ReminderStateRepository {
    pub fn get(
        &self,
        connection: &Connection,
        reminder_type: ReminderType,
    ) -> rusqlite::Result<Option<ReminderStateDto>> {
        connection
            .query_row(
                "SELECT
                    type,
                    last_completed_at,
                    schedule_anchor_at,
                    last_reminded_at,
                    next_due_at,
                    is_paused,
                    paused_until,
                    last_snoozed_at,
                    snooze_until,
                    updated_at
                 FROM reminder_state
                 WHERE type = ?1",
                [reminder_type.as_str()],
                map_reminder_state_row,
            )
            .optional()
    }

    pub fn list(&self, connection: &Connection) -> rusqlite::Result<Vec<ReminderStateDto>> {
        let mut statement = connection.prepare(
            "SELECT
                type,
                last_completed_at,
                schedule_anchor_at,
                last_reminded_at,
                next_due_at,
                is_paused,
                paused_until,
                last_snoozed_at,
                snooze_until,
                updated_at
             FROM reminder_state
             ORDER BY CASE type
                WHEN 'water' THEN 0
                WHEN 'break' THEN 1
                ELSE 2
             END",
        )?;
        let rows = statement.query_map([], map_reminder_state_row)?;

        rows.collect()
    }

    pub fn update(
        &self,
        connection: &Connection,
        state: &ReminderStateDto,
    ) -> rusqlite::Result<ReminderStateDto> {
        let updated_rows = connection.execute(
            "UPDATE reminder_state
             SET last_completed_at = ?2,
                 schedule_anchor_at = ?3,
                 last_reminded_at = ?4,
                 next_due_at = ?5,
                 is_paused = ?6,
                 paused_until = ?7,
                 last_snoozed_at = ?8,
                 snooze_until = ?9,
                 updated_at = ?10
             WHERE type = ?1",
            params![
                state.reminder_type.as_str(),
                state.last_completed_at.as_deref(),
                state.schedule_anchor_at.as_deref(),
                state.last_reminded_at.as_deref(),
                state.next_due_at.as_deref(),
                state.is_paused,
                state.paused_until.as_deref(),
                state.last_snoozed_at.as_deref(),
                state.snooze_until.as_deref(),
                state.updated_at.as_str(),
            ],
        )?;

        if updated_rows == 0 {
            return Err(rusqlite::Error::QueryReturnedNoRows);
        }

        self.get(connection, state.reminder_type)?
            .ok_or(rusqlite::Error::QueryReturnedNoRows)
    }

    pub fn clear_last_completed_today(
        &self,
        connection: &Connection,
        now_unix_seconds: i64,
    ) -> rusqlite::Result<usize> {
        let (start_at, end_at) = local_day_window(connection, now_unix_seconds)?;

        connection.execute(
            "UPDATE reminder_state
             SET last_completed_at = NULL,
                 updated_at = strftime('%Y-%m-%dT%H:%M:%SZ', ?3, 'unixepoch')
             WHERE last_completed_at >= ?1 AND last_completed_at < ?2",
            params![start_at, end_at, now_unix_seconds],
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReminderHistoryRecord {
    pub id: i64,
    pub reminder_type: ReminderType,
    pub triggered_at: String,
    pub status: ReminderHistoryStatus,
    pub action_taken: Option<ReminderHistoryAction>,
    pub action_taken_at: Option<String>,
}

#[derive(Debug, Default)]
pub struct ReminderHistoryRepository;

impl ReminderHistoryRepository {
    pub fn insert_shown(
        &self,
        connection: &Connection,
        reminder_type: ReminderType,
        triggered_at: &str,
    ) -> rusqlite::Result<ReminderHistoryRecord> {
        connection.execute(
            "INSERT INTO reminder_history (
                type,
                triggered_at,
                status,
                action_taken,
                action_taken_at
            ) VALUES (?1, ?2, ?3, NULL, NULL)",
            params![
                reminder_type.as_str(),
                triggered_at,
                ReminderHistoryStatus::Shown.as_str(),
            ],
        )?;

        self.get_by_id(connection, connection.last_insert_rowid())
    }

    pub fn latest_shown(
        &self,
        connection: &Connection,
        reminder_type: ReminderType,
    ) -> rusqlite::Result<Option<ReminderHistoryRecord>> {
        connection
            .query_row(
                "SELECT
                    id,
                    type,
                    triggered_at,
                    status,
                    action_taken,
                    action_taken_at
                 FROM reminder_history
                 WHERE type = ?1 AND status = ?2
                 ORDER BY triggered_at DESC, id DESC
                 LIMIT 1",
                params![
                    reminder_type.as_str(),
                    ReminderHistoryStatus::Shown.as_str()
                ],
                map_reminder_history_row,
            )
            .optional()
    }

    pub fn mark_latest_shown_as_acted(
        &self,
        connection: &Connection,
        reminder_type: ReminderType,
        action_taken: ReminderHistoryAction,
        action_taken_at: &str,
    ) -> rusqlite::Result<Option<ReminderHistoryRecord>> {
        let Some(current) = self.latest_shown(connection, reminder_type)? else {
            return Ok(None);
        };

        let updated_rows = connection.execute(
            "UPDATE reminder_history
             SET status = ?2,
                 action_taken = ?3,
                 action_taken_at = ?4
             WHERE id = ?1 AND status = ?5",
            params![
                current.id,
                ReminderHistoryStatus::Acted.as_str(),
                action_taken.as_str(),
                action_taken_at,
                ReminderHistoryStatus::Shown.as_str(),
            ],
        )?;

        if updated_rows == 0 {
            return Ok(None);
        }

        self.get_by_id(connection, current.id).map(Some)
    }

    pub fn expire_latest_shown(
        &self,
        connection: &Connection,
        reminder_type: ReminderType,
        expired_at: &str,
    ) -> rusqlite::Result<Option<ReminderHistoryRecord>> {
        let Some(current) = self.latest_shown(connection, reminder_type)? else {
            return Ok(None);
        };

        let updated_rows = connection.execute(
            "UPDATE reminder_history
             SET status = ?2,
                 action_taken = ?3,
                 action_taken_at = ?4
             WHERE id = ?1 AND status = ?5",
            params![
                current.id,
                ReminderHistoryStatus::Expired.as_str(),
                ReminderHistoryAction::Ignored.as_str(),
                expired_at,
                ReminderHistoryStatus::Shown.as_str(),
            ],
        )?;

        if updated_rows == 0 {
            return Ok(None);
        }

        self.get_by_id(connection, current.id).map(Some)
    }

    pub fn list_recent(
        &self,
        connection: &Connection,
        limit: i64,
        offset: i64,
    ) -> rusqlite::Result<Vec<ReminderHistoryRecord>> {
        let mut statement = connection.prepare(
            "SELECT
                id,
                type,
                triggered_at,
                status,
                action_taken,
                action_taken_at
             FROM reminder_history
             ORDER BY triggered_at DESC, id DESC
             LIMIT ?1 OFFSET ?2",
        )?;
        let rows = statement.query_map(params![limit, offset], map_reminder_history_row)?;

        rows.collect()
    }

    pub fn delete_all(&self, connection: &Connection) -> rusqlite::Result<usize> {
        connection.execute("DELETE FROM reminder_history", [])
    }

    pub fn delete_today(
        &self,
        connection: &Connection,
        now_unix_seconds: i64,
    ) -> rusqlite::Result<usize> {
        let (start_at, end_at) = local_day_window(connection, now_unix_seconds)?;

        connection.execute(
            "DELETE FROM reminder_history WHERE triggered_at >= ?1 AND triggered_at < ?2",
            params![start_at, end_at],
        )
    }

    pub fn average_response_seconds_today(
        &self,
        connection: &Connection,
        now_unix_seconds: i64,
    ) -> rusqlite::Result<Option<i64>> {
        let (start_at, end_at) = local_day_window(connection, now_unix_seconds)?;

        self.average_response_seconds_since(connection, &start_at, &end_at)
    }

    pub fn average_response_seconds_week(
        &self,
        connection: &Connection,
        now_unix_seconds: i64,
    ) -> rusqlite::Result<Option<i64>> {
        let (start_at, end_at) = local_week_window(connection, now_unix_seconds)?;

        self.average_response_seconds_since(connection, &start_at, &end_at)
    }

    pub fn average_response_seconds_since(
        &self,
        connection: &Connection,
        start_at: &str,
        end_at: &str,
    ) -> rusqlite::Result<Option<i64>> {
        connection.query_row(
            "SELECT CAST(AVG(strftime('%s', action_taken_at) - strftime('%s', triggered_at)) AS INTEGER)
             FROM reminder_history
             WHERE status = ?1
               AND action_taken_at IS NOT NULL
               AND triggered_at >= ?2
               AND triggered_at < ?3",
            params![ReminderHistoryStatus::Acted.as_str(), start_at, end_at],
            |row| row.get(0),
        )
    }

    fn get_by_id(
        &self,
        connection: &Connection,
        reminder_id: i64,
    ) -> rusqlite::Result<ReminderHistoryRecord> {
        connection.query_row(
            "SELECT
                id,
                type,
                triggered_at,
                status,
                action_taken,
                action_taken_at
             FROM reminder_history
             WHERE id = ?1",
            [reminder_id],
            map_reminder_history_row,
        )
    }
}

fn map_settings_row(row: &Row<'_>) -> rusqlite::Result<SettingsDto> {
    Ok(SettingsDto {
        water_interval_minutes: row.get(0)?,
        break_interval_minutes: row.get(1)?,
        water_enabled: row.get(2)?,
        break_enabled: row.get(3)?,
        quiet_hours_enabled: row.get(4)?,
        quiet_start_time: row.get(5)?,
        quiet_end_time: row.get(6)?,
        idle_pause_enabled: row.get(7)?,
        idle_threshold_minutes: row.get(8)?,
        auto_start_enabled: row.get(9)?,
        reminder_sound_enabled: row.get(10)?,
        created_at: row.get(11)?,
        updated_at: row.get(12)?,
    })
}

fn map_completion_stats_row(row: &Row<'_>) -> rusqlite::Result<CompletionStatsRecord> {
    Ok(CompletionStatsRecord {
        water_completed_count: row.get(0)?,
        break_completed_count: row.get(1)?,
        total_completed_count: row.get(2)?,
        snoozed_count: row.get(3)?,
    })
}

fn map_activity_log_row(row: &Row<'_>) -> rusqlite::Result<ActivityLogRecord> {
    Ok(ActivityLogRecord {
        id: row.get(0)?,
        reminder_type: parse_reminder_type(row.get(1)?)?,
        action: parse_log_action(row.get(2)?)?,
        source: parse_log_source(row.get(3)?)?,
        occurred_at: row.get(4)?,
        related_reminder_id: row.get(5)?,
        note: row.get(6)?,
    })
}

fn map_reminder_state_row(row: &Row<'_>) -> rusqlite::Result<ReminderStateDto> {
    Ok(ReminderStateDto {
        reminder_type: parse_reminder_type(row.get(0)?)?,
        last_completed_at: row.get(1)?,
        schedule_anchor_at: row.get(2)?,
        last_reminded_at: row.get(3)?,
        next_due_at: row.get(4)?,
        is_paused: row.get(5)?,
        paused_until: row.get(6)?,
        last_snoozed_at: row.get(7)?,
        snooze_until: row.get(8)?,
        updated_at: row.get(9)?,
    })
}

fn map_reminder_history_row(row: &Row<'_>) -> rusqlite::Result<ReminderHistoryRecord> {
    Ok(ReminderHistoryRecord {
        id: row.get(0)?,
        reminder_type: parse_reminder_type(row.get(1)?)?,
        triggered_at: row.get(2)?,
        status: parse_reminder_history_status(row.get(3)?)?,
        action_taken: row
            .get::<_, Option<String>>(4)?
            .map(parse_reminder_history_action)
            .transpose()?,
        action_taken_at: row.get(5)?,
    })
}

fn map_daily_trend_row(row: &Row<'_>) -> rusqlite::Result<DailyTrendPointDto> {
    Ok(DailyTrendPointDto {
        date: row.get(0)?,
        water_completed_count: row.get(1)?,
        break_completed_count: row.get(2)?,
        total_completed_count: row.get(3)?,
    })
}

fn parse_reminder_type(value: String) -> rusqlite::Result<ReminderType> {
    match value.as_str() {
        "water" => Ok(ReminderType::Water),
        "break" => Ok(ReminderType::Break),
        _ => Err(invalid_text_value("reminder type", value)),
    }
}

fn parse_log_action(value: String) -> rusqlite::Result<LogAction> {
    match value.as_str() {
        "completed" => Ok(LogAction::Completed),
        "snoozed" => Ok(LogAction::Snoozed),
        "skipped" => Ok(LogAction::Skipped),
        "auto_reset" => Ok(LogAction::AutoReset),
        _ => Err(invalid_text_value("log action", value)),
    }
}

fn parse_log_source(value: String) -> rusqlite::Result<LogSource> {
    match value.as_str() {
        "manual" => Ok(LogSource::Manual),
        "tray" => Ok(LogSource::Tray),
        "notification" => Ok(LogSource::Notification),
        "system" => Ok(LogSource::System),
        "reminder_window" => Ok(LogSource::ReminderWindow),
        _ => Err(invalid_text_value("log source", value)),
    }
}

fn parse_reminder_history_status(value: String) -> rusqlite::Result<ReminderHistoryStatus> {
    match value.as_str() {
        "shown" => Ok(ReminderHistoryStatus::Shown),
        "acted" => Ok(ReminderHistoryStatus::Acted),
        "expired" => Ok(ReminderHistoryStatus::Expired),
        _ => Err(invalid_text_value("reminder history status", value)),
    }
}

fn parse_reminder_history_action(value: String) -> rusqlite::Result<ReminderHistoryAction> {
    match value.as_str() {
        "completed" => Ok(ReminderHistoryAction::Completed),
        "snoozed" => Ok(ReminderHistoryAction::Snoozed),
        "ignored" => Ok(ReminderHistoryAction::Ignored),
        _ => Err(invalid_text_value("reminder history action", value)),
    }
}

fn local_day_window(
    connection: &Connection,
    now_unix_seconds: i64,
) -> rusqlite::Result<(String, String)> {
    connection.query_row(
        "SELECT
            strftime('%Y-%m-%dT%H:%M:%SZ', date(?1, 'unixepoch', 'localtime'), 'utc'),
            strftime('%Y-%m-%dT%H:%M:%SZ', date(?1, 'unixepoch', 'localtime', '+1 day'), 'utc')",
        [now_unix_seconds],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
}

fn local_week_window(
    connection: &Connection,
    now_unix_seconds: i64,
) -> rusqlite::Result<(String, String)> {
    connection.query_row(
        "WITH base(local_date) AS (
            SELECT date(?1, 'unixepoch', 'localtime')
        )
        SELECT
            strftime(
                '%Y-%m-%dT%H:%M:%SZ',
                date(base.local_date, '-' || ((CAST(strftime('%w', base.local_date) AS INTEGER) + 6) % 7) || ' days'),
                'utc'
            ),
            strftime(
                '%Y-%m-%dT%H:%M:%SZ',
                date(base.local_date, '-' || ((CAST(strftime('%w', base.local_date) AS INTEGER) + 6) % 7) || ' days', '+7 days'),
                'utc'
            )
        FROM base",
        [now_unix_seconds],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
}

fn recent_local_days_window(
    connection: &Connection,
    now_unix_seconds: i64,
    days: i64,
) -> rusqlite::Result<(String, String)> {
    connection.query_row(
        "SELECT
            strftime('%Y-%m-%dT%H:%M:%SZ', date(?1, 'unixepoch', 'localtime', '-' || (?2 - 1) || ' days'), 'utc'),
            strftime('%Y-%m-%dT%H:%M:%SZ', date(?1, 'unixepoch', 'localtime', '+1 day'), 'utc')",
        params![now_unix_seconds, days],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
}

fn invalid_text_value(field_name: &'static str, value: String) -> rusqlite::Error {
    rusqlite::Error::FromSqlConversionFailure(
        0,
        Type::Text,
        Box::new(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("invalid {field_name}: {value}"),
        )),
    )
}

impl From<ActivityLogRecord> for ActivityLogDto {
    fn from(value: ActivityLogRecord) -> Self {
        Self {
            id: value.id,
            reminder_type: value.reminder_type,
            action: value.action,
            source: value.source,
            occurred_at: value.occurred_at,
            related_reminder_id: value.related_reminder_id,
            note: value.note,
        }
    }
}

impl From<ReminderHistoryRecord> for ReminderHistoryDto {
    fn from(value: ReminderHistoryRecord) -> Self {
        Self {
            id: value.id,
            reminder_type: value.reminder_type,
            triggered_at: value.triggered_at,
            status: value.status,
            action_taken: value.action_taken,
            action_taken_at: value.action_taken_at,
        }
    }
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use rusqlite::params;

    use super::{
        ActivityLogRecord, NewActivityLog, ReminderHistoryAction, ReminderHistoryRecord,
        ReminderHistoryStatus, ReminderStateRepository, RepositorySet,
    };
    use crate::db::migrations::MigrationRunner;
    use crate::domain::{LogAction, LogSource, ReminderStateDto, ReminderType};

    fn setup_connection() -> rusqlite::Result<Connection> {
        let mut connection = Connection::open_in_memory()?;
        MigrationRunner::new().run(&mut connection)?;
        connection.execute_batch(
            "INSERT INTO settings (
                id,
                water_interval_minutes,
                break_interval_minutes,
                water_enabled,
                break_enabled,
                quiet_hours_enabled,
                quiet_start_time,
                quiet_end_time,
                idle_pause_enabled,
                idle_threshold_minutes,
                auto_start_enabled,
                reminder_sound_enabled,
                created_at,
                updated_at
            ) VALUES (
                1,
                45,
                60,
                1,
                1,
                1,
                '22:30',
                '08:00',
                1,
                10,
                1,
                1,
                '2026-01-01T09:00:00Z',
                '2026-01-01T09:00:00Z'
            );

            INSERT INTO reminder_state (
                type,
                last_completed_at,
                schedule_anchor_at,
                last_reminded_at,
                next_due_at,
                is_paused,
                paused_until,
                last_snoozed_at,
                snooze_until,
                updated_at
            ) VALUES
                ('water', '2026-01-01T09:00:00Z', '2026-01-01T09:00:00Z', NULL, '2026-01-01T09:45:00Z', 0, NULL, NULL, NULL, '2026-01-01T09:00:00Z'),
                ('break', '2026-01-01T09:00:00Z', '2026-01-01T09:00:00Z', NULL, '2026-01-01T10:00:00Z', 0, NULL, NULL, NULL, '2026-01-01T09:00:00Z');",
        )?;

        Ok(connection)
    }

    #[test]
    fn activity_log_insert_should_persist_and_return_inserted_row() -> rusqlite::Result<()> {
        let connection = setup_connection()?;
        let repositories = RepositorySet::new();

        let reminder = repositories.reminder_history().insert_shown(
            &connection,
            ReminderType::Water,
            "2026-01-01T09:04:00Z",
        )?;
        let inserted = repositories.activity_logs().insert(
            &connection,
            NewActivityLog {
                reminder_type: ReminderType::Water,
                action: LogAction::Completed,
                source: LogSource::Manual,
                occurred_at: "2026-01-01T09:05:00Z",
                related_reminder_id: Some(reminder.id),
                note: Some("first glass"),
            },
        )?;

        assert_eq!(
            inserted,
            ActivityLogRecord {
                id: inserted.id,
                reminder_type: ReminderType::Water,
                action: LogAction::Completed,
                source: LogSource::Manual,
                occurred_at: "2026-01-01T09:05:00Z".to_string(),
                related_reminder_id: Some(reminder.id),
                note: Some("first glass".to_string()),
            }
        );

        Ok(())
    }

    #[test]
    fn activity_log_list_recent_should_return_descending_rows() -> rusqlite::Result<()> {
        let connection = setup_connection()?;
        let repositories = RepositorySet::new();

        repositories.activity_logs().insert(
            &connection,
            NewActivityLog {
                reminder_type: ReminderType::Water,
                action: LogAction::Completed,
                source: LogSource::Manual,
                occurred_at: "2026-01-01T09:05:00Z",
                related_reminder_id: None,
                note: None,
            },
        )?;
        repositories.activity_logs().insert(
            &connection,
            NewActivityLog {
                reminder_type: ReminderType::Break,
                action: LogAction::Snoozed,
                source: LogSource::Tray,
                occurred_at: "2026-01-01T09:10:00Z",
                related_reminder_id: None,
                note: None,
            },
        )?;

        let logs = repositories
            .activity_logs()
            .list_recent(&connection, 10, 0)?;

        assert_eq!(logs.len(), 2);
        assert_eq!(logs[0].reminder_type, ReminderType::Break);
        assert_eq!(logs[0].occurred_at, "2026-01-01T09:10:00Z");
        assert_eq!(logs[1].reminder_type, ReminderType::Water);
        assert_eq!(logs[1].occurred_at, "2026-01-01T09:05:00Z");

        Ok(())
    }

    #[test]
    fn reminder_state_update_should_replace_existing_row_values() -> rusqlite::Result<()> {
        let connection = setup_connection()?;
        let repository = ReminderStateRepository;

        let updated = repository.update(
            &connection,
            &ReminderStateDto {
                reminder_type: ReminderType::Water,
                last_completed_at: Some("2026-01-01T09:12:00Z".to_string()),
                schedule_anchor_at: Some("2026-01-01T09:12:00Z".to_string()),
                last_reminded_at: Some("2026-01-01T09:10:00Z".to_string()),
                next_due_at: Some("2026-01-01T09:57:00Z".to_string()),
                is_paused: true,
                paused_until: Some("2026-01-01T09:30:00Z".to_string()),
                last_snoozed_at: Some("2026-01-01T09:08:00Z".to_string()),
                snooze_until: Some("2026-01-01T09:18:00Z".to_string()),
                updated_at: "2026-01-01T09:12:00Z".to_string(),
            },
        )?;

        assert_eq!(updated.reminder_type, ReminderType::Water);
        assert_eq!(
            updated.last_completed_at.as_deref(),
            Some("2026-01-01T09:12:00Z")
        );
        assert_eq!(
            updated.schedule_anchor_at.as_deref(),
            Some("2026-01-01T09:12:00Z")
        );
        assert_eq!(
            updated.last_reminded_at.as_deref(),
            Some("2026-01-01T09:10:00Z")
        );
        assert_eq!(updated.next_due_at.as_deref(), Some("2026-01-01T09:57:00Z"));
        assert!(updated.is_paused);
        assert_eq!(
            updated.paused_until.as_deref(),
            Some("2026-01-01T09:30:00Z")
        );
        assert_eq!(
            updated.last_snoozed_at.as_deref(),
            Some("2026-01-01T09:08:00Z")
        );
        assert_eq!(
            updated.snooze_until.as_deref(),
            Some("2026-01-01T09:18:00Z")
        );
        assert_eq!(updated.updated_at, "2026-01-01T09:12:00Z");

        Ok(())
    }

    #[test]
    fn reminder_history_mark_latest_shown_as_acted_should_backfill_latest_open_row(
    ) -> rusqlite::Result<()> {
        let connection = setup_connection()?;
        let repositories = RepositorySet::new();

        repositories.reminder_history().insert_shown(
            &connection,
            ReminderType::Water,
            "2026-01-01T09:00:00Z",
        )?;
        repositories.reminder_history().insert_shown(
            &connection,
            ReminderType::Water,
            "2026-01-01T09:05:00Z",
        )?;

        let updated = repositories.reminder_history().mark_latest_shown_as_acted(
            &connection,
            ReminderType::Water,
            ReminderHistoryAction::Completed,
            "2026-01-01T09:06:00Z",
        )?;

        assert_eq!(
            updated,
            Some(ReminderHistoryRecord {
                id: 2,
                reminder_type: ReminderType::Water,
                triggered_at: "2026-01-01T09:05:00Z".to_string(),
                status: ReminderHistoryStatus::Acted,
                action_taken: Some(ReminderHistoryAction::Completed),
                action_taken_at: Some("2026-01-01T09:06:00Z".to_string()),
            })
        );

        let rows = repositories
            .reminder_history()
            .list_recent(&connection, 10, 0)?;
        assert_eq!(rows[0].id, 2);
        assert_eq!(rows[0].status, ReminderHistoryStatus::Acted);
        assert_eq!(rows[1].id, 1);
        assert_eq!(rows[1].status, ReminderHistoryStatus::Shown);

        Ok(())
    }

    #[test]
    fn reminder_history_expire_latest_shown_should_mark_row_as_ignored() -> rusqlite::Result<()> {
        let connection = setup_connection()?;
        let repositories = RepositorySet::new();

        repositories.reminder_history().insert_shown(
            &connection,
            ReminderType::Break,
            "2026-01-01T10:00:00Z",
        )?;

        let updated = repositories.reminder_history().expire_latest_shown(
            &connection,
            ReminderType::Break,
            "2026-01-01T10:05:00Z",
        )?;

        assert_eq!(
            updated,
            Some(ReminderHistoryRecord {
                id: 1,
                reminder_type: ReminderType::Break,
                triggered_at: "2026-01-01T10:00:00Z".to_string(),
                status: ReminderHistoryStatus::Expired,
                action_taken: Some(ReminderHistoryAction::Ignored),
                action_taken_at: Some("2026-01-01T10:05:00Z".to_string()),
            })
        );

        Ok(())
    }

    #[test]
    fn activity_log_delete_all_should_clear_all_rows() -> rusqlite::Result<()> {
        let connection = setup_connection()?;
        let repositories = RepositorySet::new();

        repositories.activity_logs().insert(
            &connection,
            NewActivityLog {
                reminder_type: ReminderType::Water,
                action: LogAction::Completed,
                source: LogSource::Manual,
                occurred_at: "2026-01-01T09:05:00Z",
                related_reminder_id: None,
                note: None,
            },
        )?;
        repositories.activity_logs().insert(
            &connection,
            NewActivityLog {
                reminder_type: ReminderType::Break,
                action: LogAction::Snoozed,
                source: LogSource::Tray,
                occurred_at: "2026-01-01T09:10:00Z",
                related_reminder_id: None,
                note: None,
            },
        )?;

        let deleted_rows = repositories.activity_logs().delete_all(&connection)?;
        let remaining = repositories
            .activity_logs()
            .list_recent(&connection, 10, 0)?;

        assert_eq!(deleted_rows, 2);
        assert!(remaining.is_empty());

        Ok(())
    }

    #[test]
    fn activity_log_delete_today_should_clear_only_rows_in_local_day_window() -> rusqlite::Result<()>
    {
        let connection = setup_connection()?;
        let repositories = RepositorySet::new();
        let (day_start, day_end) = super::local_day_window(&connection, 1_767_261_600)?;
        let before_day = shift_timestamp(&connection, &day_start, -1)?;
        let in_day = shift_timestamp(&connection, &day_start, 60)?;
        let at_end = day_end.clone();

        repositories.activity_logs().insert(
            &connection,
            NewActivityLog {
                reminder_type: ReminderType::Water,
                action: LogAction::Completed,
                source: LogSource::Manual,
                occurred_at: &before_day,
                related_reminder_id: None,
                note: Some("before"),
            },
        )?;
        repositories.activity_logs().insert(
            &connection,
            NewActivityLog {
                reminder_type: ReminderType::Water,
                action: LogAction::Completed,
                source: LogSource::Manual,
                occurred_at: &in_day,
                related_reminder_id: None,
                note: Some("today"),
            },
        )?;
        repositories.activity_logs().insert(
            &connection,
            NewActivityLog {
                reminder_type: ReminderType::Break,
                action: LogAction::Snoozed,
                source: LogSource::Tray,
                occurred_at: &at_end,
                related_reminder_id: None,
                note: Some("next-day-edge"),
            },
        )?;

        let deleted_rows = repositories
            .activity_logs()
            .delete_today(&connection, 1_767_261_600)?;
        let remaining = repositories
            .activity_logs()
            .list_recent(&connection, 10, 0)?;

        assert_eq!(deleted_rows, 1);
        assert_eq!(remaining.len(), 2);
        assert_eq!(remaining[0].note.as_deref(), Some("next-day-edge"));
        assert_eq!(remaining[1].note.as_deref(), Some("before"));

        Ok(())
    }

    #[test]
    fn reminder_state_clear_last_completed_today_should_clear_only_rows_in_local_day_window(
    ) -> rusqlite::Result<()> {
        let connection = setup_connection()?;
        let repository = ReminderStateRepository;
        let (day_start, _) = super::local_day_window(&connection, 1_767_261_600)?;
        let before_day = shift_timestamp(&connection, &day_start, -1)?;
        let in_day = shift_timestamp(&connection, &day_start, 120)?;

        connection.execute(
            "UPDATE reminder_state
             SET last_completed_at = ?1,
                 schedule_anchor_at = ?1,
                 updated_at = '2026-01-01T08:00:00Z'
             WHERE type = 'water'",
            params![&before_day],
        )?;
        connection.execute(
            "UPDATE reminder_state
             SET last_completed_at = ?1,
                 schedule_anchor_at = ?1,
                 updated_at = '2026-01-01T08:00:00Z'
             WHERE type = 'break'",
            params![&in_day],
        )?;

        let updated_rows = repository.clear_last_completed_today(&connection, 1_767_261_600)?;
        let water_state = repository
            .get(&connection, ReminderType::Water)?
            .ok_or(rusqlite::Error::QueryReturnedNoRows)?;
        let break_state = repository
            .get(&connection, ReminderType::Break)?
            .ok_or(rusqlite::Error::QueryReturnedNoRows)?;

        assert_eq!(updated_rows, 1);
        assert_eq!(
            water_state.last_completed_at.as_deref(),
            Some(before_day.as_str())
        );
        assert_eq!(
            water_state.schedule_anchor_at.as_deref(),
            Some(before_day.as_str())
        );
        assert_eq!(water_state.updated_at, "2026-01-01T08:00:00Z");
        assert_eq!(break_state.last_completed_at, None);
        assert_eq!(
            break_state.schedule_anchor_at.as_deref(),
            Some(in_day.as_str())
        );
        assert_eq!(break_state.updated_at, "2026-01-01T10:00:00Z");

        Ok(())
    }

    #[test]
    fn reminder_history_delete_all_should_clear_all_rows() -> rusqlite::Result<()> {
        let connection = setup_connection()?;
        let repositories = RepositorySet::new();

        repositories.reminder_history().insert_shown(
            &connection,
            ReminderType::Water,
            "2026-01-01T09:00:00Z",
        )?;
        repositories.reminder_history().insert_shown(
            &connection,
            ReminderType::Break,
            "2026-01-01T10:00:00Z",
        )?;

        let deleted_rows = repositories.reminder_history().delete_all(&connection)?;
        let remaining = repositories
            .reminder_history()
            .list_recent(&connection, 10, 0)?;

        assert_eq!(deleted_rows, 2);
        assert!(remaining.is_empty());

        Ok(())
    }

    #[test]
    fn reminder_history_delete_today_should_clear_only_rows_in_local_day_window(
    ) -> rusqlite::Result<()> {
        let connection = setup_connection()?;
        let repositories = RepositorySet::new();
        let (day_start, day_end) = super::local_day_window(&connection, 1_767_261_600)?;
        let before_day = shift_timestamp(&connection, &day_start, -1)?;
        let in_day = shift_timestamp(&connection, &day_start, 120)?;
        let at_end = day_end.clone();

        connection.execute(
            "INSERT INTO reminder_history (type, triggered_at, status, action_taken, action_taken_at)
             VALUES (?1, ?2, ?3, NULL, NULL)",
            params![
                ReminderType::Water.as_str(),
                before_day,
                ReminderHistoryStatus::Shown.as_str(),
            ],
        )?;
        connection.execute(
            "INSERT INTO reminder_history (type, triggered_at, status, action_taken, action_taken_at)
             VALUES (?1, ?2, ?3, NULL, NULL)",
            params![
                ReminderType::Water.as_str(),
                in_day,
                ReminderHistoryStatus::Shown.as_str(),
            ],
        )?;
        connection.execute(
            "INSERT INTO reminder_history (type, triggered_at, status, action_taken, action_taken_at)
             VALUES (?1, ?2, ?3, NULL, NULL)",
            params![
                ReminderType::Break.as_str(),
                at_end,
                ReminderHistoryStatus::Shown.as_str(),
            ],
        )?;

        let deleted_rows = repositories
            .reminder_history()
            .delete_today(&connection, 1_767_261_600)?;
        let remaining = repositories
            .reminder_history()
            .list_recent(&connection, 10, 0)?;

        assert_eq!(deleted_rows, 1);
        assert_eq!(remaining.len(), 2);
        assert_eq!(remaining[0].triggered_at, day_end);
        assert_eq!(
            remaining[1].triggered_at,
            shift_timestamp(&connection, &day_start, -1)?
        );

        Ok(())
    }

    fn shift_timestamp(
        connection: &Connection,
        timestamp: &str,
        seconds: i64,
    ) -> rusqlite::Result<String> {
        connection.query_row(
            "SELECT strftime('%Y-%m-%dT%H:%M:%SZ', ?1, ?2 || ' seconds')",
            params![timestamp, seconds],
            |row| row.get(0),
        )
    }
}

use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::Connection;
use tauri::State;

use crate::db::repositories::{CompletionStatsRecord, RepositorySet};
use crate::domain::{ReminderStateDto, TodayStatsDto, WeekStatsDto};
use crate::state::app_state::AppState;

#[tauri::command]
pub fn get_reminder_state(state: State<'_, AppState>) -> Result<Vec<ReminderStateDto>, String> {
    state
        .database()
        .with_connection(load_reminder_state)
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn get_today_stats(state: State<'_, AppState>) -> Result<TodayStatsDto, String> {
    let now_unix_seconds = system_time_to_unix_seconds(state.clock().now())?;

    state
        .database()
        .with_connection(|connection, repositories| {
            load_today_stats(connection, repositories, now_unix_seconds)
        })
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn get_week_stats(state: State<'_, AppState>) -> Result<WeekStatsDto, String> {
    let now_unix_seconds = system_time_to_unix_seconds(state.clock().now())?;

    state
        .database()
        .with_connection(|connection, repositories| {
            load_week_stats(connection, repositories, now_unix_seconds)
        })
        .map_err(|error| error.to_string())
}

fn load_reminder_state(
    connection: &Connection,
    repositories: &RepositorySet,
) -> rusqlite::Result<Vec<ReminderStateDto>> {
    repositories.reminder_state().list(connection)
}

fn load_today_stats(
    connection: &Connection,
    repositories: &RepositorySet,
    now_unix_seconds: i64,
) -> rusqlite::Result<TodayStatsDto> {
    let summary = repositories
        .activity_logs()
        .today_summary(connection, now_unix_seconds)?;
    let average_response_seconds = repositories
        .reminder_history()
        .average_response_seconds_today(connection, now_unix_seconds)?;

    Ok(build_today_stats(summary, average_response_seconds))
}

fn load_week_stats(
    connection: &Connection,
    repositories: &RepositorySet,
    now_unix_seconds: i64,
) -> rusqlite::Result<WeekStatsDto> {
    let summary = repositories
        .activity_logs()
        .week_summary(connection, now_unix_seconds)?;
    let average_response_seconds = repositories
        .reminder_history()
        .average_response_seconds_week(connection, now_unix_seconds)?;
    let daily_trend = repositories
        .activity_logs()
        .recent_daily_trend(connection, now_unix_seconds)?;

    Ok(WeekStatsDto {
        water_completed_count: summary.water_completed_count,
        break_completed_count: summary.break_completed_count,
        total_completed_count: summary.total_completed_count,
        snoozed_count: summary.snoozed_count,
        average_response_seconds,
        daily_trend,
    })
}

fn build_today_stats(
    summary: CompletionStatsRecord,
    average_response_seconds: Option<i64>,
) -> TodayStatsDto {
    TodayStatsDto {
        water_completed_count: summary.water_completed_count,
        break_completed_count: summary.break_completed_count,
        total_completed_count: summary.total_completed_count,
        snoozed_count: summary.snoozed_count,
        average_response_seconds,
    }
}

fn system_time_to_unix_seconds(timestamp: SystemTime) -> Result<i64, String> {
    let duration_since_epoch = timestamp
        .duration_since(UNIX_EPOCH)
        .map_err(|error| error.to_string())?;

    i64::try_from(duration_since_epoch.as_secs()).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use rusqlite::{params, Connection};

    use super::{build_today_stats, load_reminder_state, load_today_stats, load_week_stats};
    use crate::db::{
        migrations::MigrationRunner,
        repositories::{CompletionStatsRecord, RepositorySet},
    };
    use crate::domain::{LogAction, LogSource, ReminderType};

    const NOW_UNIX_SECONDS: i64 = 1_767_261_600;

    fn setup_connection() -> rusqlite::Result<Connection> {
        let mut connection = Connection::open_in_memory()?;
        MigrationRunner::new().run(&mut connection)?;
        connection.execute_batch(
            "INSERT INTO reminder_state (
                type,
                last_completed_at,
                last_reminded_at,
                next_due_at,
                is_paused,
                paused_until,
                last_snoozed_at,
                snooze_until,
                updated_at
            ) VALUES
                ('water', '2026-01-01T09:00:00Z', NULL, '2026-01-01T09:45:00Z', 0, NULL, NULL, NULL, '2026-01-01T09:00:00Z'),
                ('break', '2026-01-01T09:00:00Z', NULL, '2026-01-01T10:00:00Z', 0, NULL, NULL, NULL, '2026-01-01T09:00:00Z');",
        )?;

        Ok(connection)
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

    fn insert_activity_log(
        connection: &Connection,
        repositories: &RepositorySet,
        reminder_type: ReminderType,
        action: LogAction,
        occurred_at: &str,
    ) -> rusqlite::Result<()> {
        repositories.activity_logs().insert(
            connection,
            crate::db::repositories::NewActivityLog {
                reminder_type,
                action,
                source: LogSource::Manual,
                occurred_at,
                related_reminder_id: None,
                note: None,
            },
        )?;

        Ok(())
    }

    fn insert_acted_reminder(
        connection: &Connection,
        reminder_type: ReminderType,
        triggered_at: &str,
        action_taken_at: &str,
    ) -> rusqlite::Result<()> {
        connection.execute(
            "INSERT INTO reminder_history (type, triggered_at, status, action_taken, action_taken_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                reminder_type.as_str(),
                triggered_at,
                crate::domain::ReminderHistoryStatus::Acted.as_str(),
                crate::domain::ReminderHistoryAction::Completed.as_str(),
                action_taken_at,
            ],
        )?;

        Ok(())
    }

    #[test]
    fn get_reminder_state_should_return_rows_in_water_then_break_order() -> rusqlite::Result<()> {
        let connection = setup_connection()?;
        let repositories = RepositorySet::new();

        let reminder_state = load_reminder_state(&connection, &repositories)?;

        assert_eq!(reminder_state.len(), 2);
        assert_eq!(reminder_state[0].reminder_type, ReminderType::Water);
        assert_eq!(reminder_state[1].reminder_type, ReminderType::Break);

        Ok(())
    }

    #[test]
    fn get_today_stats_should_count_only_local_today_rows() -> rusqlite::Result<()> {
        let connection = setup_connection()?;
        let repositories = RepositorySet::new();
        let (day_start, day_end) = local_day_window(&connection, NOW_UNIX_SECONDS)?;
        let just_before_day = shift_timestamp(&connection, &day_start, -1)?;
        let in_day_one = shift_timestamp(&connection, &day_start, 1)?;
        let in_day_two = shift_timestamp(&connection, &day_start, 60)?;
        let in_day_three = shift_timestamp(&connection, &day_end, -1)?;
        let at_day_end = day_end.clone();

        insert_activity_log(
            &connection,
            &repositories,
            ReminderType::Water,
            LogAction::Completed,
            &just_before_day,
        )?;
        insert_activity_log(
            &connection,
            &repositories,
            ReminderType::Water,
            LogAction::Completed,
            &in_day_one,
        )?;
        insert_activity_log(
            &connection,
            &repositories,
            ReminderType::Break,
            LogAction::Completed,
            &in_day_two,
        )?;
        insert_activity_log(
            &connection,
            &repositories,
            ReminderType::Water,
            LogAction::Snoozed,
            &in_day_three,
        )?;
        insert_activity_log(
            &connection,
            &repositories,
            ReminderType::Break,
            LogAction::Completed,
            &at_day_end,
        )?;
        insert_acted_reminder(&connection, ReminderType::Water, &in_day_one, &in_day_two)?;

        let today_stats = load_today_stats(&connection, &repositories, NOW_UNIX_SECONDS)?;

        assert_eq!(today_stats.water_completed_count, 1);
        assert_eq!(today_stats.break_completed_count, 1);
        assert_eq!(today_stats.total_completed_count, 2);
        assert_eq!(today_stats.snoozed_count, 1);
        assert_eq!(today_stats.average_response_seconds, Some(59));

        Ok(())
    }

    #[test]
    fn get_week_stats_should_return_week_totals_and_recent_trend() -> rusqlite::Result<()> {
        let connection = setup_connection()?;
        let repositories = RepositorySet::new();
        let (week_start, week_end) = local_week_window(&connection, NOW_UNIX_SECONDS)?;
        let in_week_one = shift_timestamp(&connection, &week_start, 1)?;
        let in_week_two = shift_timestamp(&connection, &week_start, 86_400 + 1)?;
        let in_week_three = shift_timestamp(&connection, &week_end, -1)?;
        let before_week = shift_timestamp(&connection, &week_start, -1)?;
        let after_week = week_end.clone();

        insert_activity_log(
            &connection,
            &repositories,
            ReminderType::Water,
            LogAction::Completed,
            &before_week,
        )?;
        insert_activity_log(
            &connection,
            &repositories,
            ReminderType::Water,
            LogAction::Completed,
            &in_week_one,
        )?;
        insert_activity_log(
            &connection,
            &repositories,
            ReminderType::Break,
            LogAction::Completed,
            &in_week_two,
        )?;
        insert_activity_log(
            &connection,
            &repositories,
            ReminderType::Water,
            LogAction::Snoozed,
            &in_week_three,
        )?;
        insert_activity_log(
            &connection,
            &repositories,
            ReminderType::Break,
            LogAction::Completed,
            &after_week,
        )?;
        insert_acted_reminder(&connection, ReminderType::Water, &in_week_one, &in_week_two)?;

        let week_stats = load_week_stats(&connection, &repositories, NOW_UNIX_SECONDS)?;

        assert_eq!(week_stats.water_completed_count, 1);
        assert_eq!(week_stats.break_completed_count, 1);
        assert_eq!(week_stats.total_completed_count, 2);
        assert_eq!(week_stats.snoozed_count, 1);
        assert_eq!(week_stats.average_response_seconds, Some(86_400));
        assert_eq!(week_stats.daily_trend.len(), 7);
        assert_eq!(
            week_stats
                .daily_trend
                .iter()
                .map(|point| point.total_completed_count)
                .sum::<i64>(),
            3
        );
        assert!(week_stats
            .daily_trend
            .iter()
            .any(|point| point.total_completed_count == 0));

        Ok(())
    }

    #[test]
    fn build_today_stats_should_copy_summary_fields() {
        let today_stats = build_today_stats(
            CompletionStatsRecord {
                water_completed_count: 2,
                break_completed_count: 3,
                total_completed_count: 5,
                snoozed_count: 1,
            },
            Some(42),
        );

        assert_eq!(today_stats.water_completed_count, 2);
        assert_eq!(today_stats.break_completed_count, 3);
        assert_eq!(today_stats.total_completed_count, 5);
        assert_eq!(today_stats.snoozed_count, 1);
        assert_eq!(today_stats.average_response_seconds, Some(42));
    }
}

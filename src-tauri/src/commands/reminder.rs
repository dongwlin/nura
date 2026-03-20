use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection};
use tauri::{AppHandle, Manager, Runtime, State};

use crate::commands::desktop::dismiss_active_reminder;
use crate::db::repositories::{NewActivityLog, RepositorySet};
use crate::domain::{
    LogAction, LogSource, ReminderHistoryAction, ReminderStateDto, ReminderType, SettingsDto,
};
use crate::state::app_state::AppState;

#[tauri::command]
pub fn log_water(
    state: State<'_, AppState>,
    source: LogSource,
) -> Result<ReminderStateDto, String> {
    log_completion_action(state.inner(), ReminderType::Water, source)
}

#[tauri::command]
pub fn log_break(
    state: State<'_, AppState>,
    source: LogSource,
) -> Result<ReminderStateDto, String> {
    log_completion_action(state.inner(), ReminderType::Break, source)
}

#[tauri::command]
pub fn snooze_reminder(
    state: State<'_, AppState>,
    r#type: ReminderType,
    minutes: i64,
    source: LogSource,
) -> Result<ReminderStateDto, String> {
    snooze_reminder_action(state.inner(), r#type, minutes, source)
}

#[tauri::command]
pub fn pause_all(
    state: State<'_, AppState>,
    minutes: i64,
) -> Result<Vec<ReminderStateDto>, String> {
    pause_all_action(state.inner(), minutes)
}

#[tauri::command]
pub fn resume_all(state: State<'_, AppState>) -> Result<Vec<ReminderStateDto>, String> {
    resume_all_action(state.inner())
}

pub fn log_completion_action(
    app_state: &AppState,
    reminder_type: ReminderType,
    source: LogSource,
) -> Result<ReminderStateDto, String> {
    let now_unix_seconds = system_time_to_unix_seconds(app_state.clock().now())?;

    app_state
        .database()
        .with_transaction(|connection, repositories| {
            apply_completion_log(
                connection,
                repositories,
                reminder_type,
                source,
                now_unix_seconds,
            )
        })
        .map_err(|error| error.to_string())
}

pub fn snooze_reminder_action(
    app_state: &AppState,
    reminder_type: ReminderType,
    minutes: i64,
    source: LogSource,
) -> Result<ReminderStateDto, String> {
    let now_unix_seconds = system_time_to_unix_seconds(app_state.clock().now())?;

    app_state
        .database()
        .with_transaction(|connection, repositories| {
            apply_snooze(
                connection,
                repositories,
                reminder_type,
                minutes,
                source,
                now_unix_seconds,
            )
        })
        .map_err(|error| error.to_string())
}

pub fn pause_all_action(
    app_state: &AppState,
    minutes: i64,
) -> Result<Vec<ReminderStateDto>, String> {
    let now_unix_seconds = system_time_to_unix_seconds(app_state.clock().now())?;

    app_state
        .database()
        .with_transaction(|connection, repositories| {
            apply_pause_all(connection, repositories, minutes, now_unix_seconds)
        })
        .map_err(|error| error.to_string())
}

pub fn resume_all_action(app_state: &AppState) -> Result<Vec<ReminderStateDto>, String> {
    let now_unix_seconds = system_time_to_unix_seconds(app_state.clock().now())?;

    app_state
        .database()
        .with_transaction(|connection, repositories| {
            apply_resume_all(connection, repositories, now_unix_seconds)
        })
        .map_err(|error| error.to_string())
}

pub fn initialize_startup_schedule_session(
    app_state: &AppState,
) -> Result<Vec<ReminderStateDto>, String> {
    let now_unix_seconds = system_time_to_unix_seconds(app_state.clock().now())?;

    app_state
        .database()
        .with_transaction(|connection, repositories| {
            apply_startup_schedule_session(connection, repositories, now_unix_seconds)
        })
        .map_err(|error| error.to_string())
}

pub fn handle_tray_log_action<R: Runtime>(
    app: &AppHandle<R>,
    reminder_type: ReminderType,
) -> Result<ReminderStateDto, String> {
    let Some(app_state) = app.try_state::<AppState>() else {
        return Err("app state is not available".to_string());
    };

    let updated_state = log_completion_action(app_state.inner(), reminder_type, LogSource::Tray)?;
    dismiss_active_reminder(app);

    Ok(updated_state)
}

pub fn handle_tray_pause_action<R: Runtime>(
    app: &AppHandle<R>,
    minutes: i64,
) -> Result<Vec<ReminderStateDto>, String> {
    let Some(app_state) = app.try_state::<AppState>() else {
        return Err("app state is not available".to_string());
    };

    let updated_states = pause_all_action(app_state.inner(), minutes)?;
    dismiss_active_reminder(app);

    Ok(updated_states)
}

fn apply_completion_log(
    connection: &Connection,
    repositories: &RepositorySet,
    reminder_type: ReminderType,
    source: LogSource,
    now_unix_seconds: i64,
) -> rusqlite::Result<ReminderStateDto> {
    let settings = repositories.settings().get(connection)?;
    let Some(mut reminder_state) = repositories
        .reminder_state()
        .get(connection, reminder_type)?
    else {
        return Err(rusqlite::Error::QueryReturnedNoRows);
    };
    let interval_minutes = interval_minutes_for(&settings, reminder_type);
    let (occurred_at, next_due_at) =
        current_and_offset_timestamps(connection, now_unix_seconds, interval_minutes)?;
    let related_reminder_id = repositories
        .reminder_history()
        .latest_shown(connection, reminder_type)?
        .map(|reminder| reminder.id);

    repositories.activity_logs().insert(
        connection,
        NewActivityLog {
            reminder_type,
            action: LogAction::Completed,
            source,
            occurred_at: &occurred_at,
            related_reminder_id,
            note: None,
        },
    )?;

    if related_reminder_id.is_some() {
        repositories.reminder_history().mark_latest_shown_as_acted(
            connection,
            reminder_type,
            ReminderHistoryAction::Completed,
            &occurred_at,
        )?;
    }

    reminder_state.last_completed_at = Some(occurred_at.clone());
    reminder_state.schedule_anchor_at = Some(occurred_at.clone());
    reminder_state.last_snoozed_at = None;
    reminder_state.snooze_until = None;
    reminder_state.next_due_at = Some(next_due_at);
    reminder_state.updated_at = occurred_at;

    repositories
        .reminder_state()
        .update(connection, &reminder_state)
}

fn apply_snooze(
    connection: &Connection,
    repositories: &RepositorySet,
    reminder_type: ReminderType,
    minutes: i64,
    source: LogSource,
    now_unix_seconds: i64,
) -> rusqlite::Result<ReminderStateDto> {
    let Some(mut reminder_state) = repositories
        .reminder_state()
        .get(connection, reminder_type)?
    else {
        return Err(rusqlite::Error::QueryReturnedNoRows);
    };
    let (occurred_at, snooze_until) =
        current_and_offset_timestamps(connection, now_unix_seconds, minutes)?;
    let related_reminder_id = repositories
        .reminder_history()
        .latest_shown(connection, reminder_type)?
        .map(|reminder| reminder.id);

    repositories.activity_logs().insert(
        connection,
        NewActivityLog {
            reminder_type,
            action: LogAction::Snoozed,
            source,
            occurred_at: &occurred_at,
            related_reminder_id,
            note: None,
        },
    )?;

    if related_reminder_id.is_some() {
        repositories.reminder_history().mark_latest_shown_as_acted(
            connection,
            reminder_type,
            ReminderHistoryAction::Snoozed,
            &occurred_at,
        )?;
    }

    reminder_state.last_snoozed_at = Some(occurred_at.clone());
    reminder_state.snooze_until = Some(snooze_until.clone());
    reminder_state.next_due_at = Some(snooze_until);
    reminder_state.updated_at = occurred_at;

    repositories
        .reminder_state()
        .update(connection, &reminder_state)
}

fn apply_pause_all(
    connection: &Connection,
    repositories: &RepositorySet,
    minutes: i64,
    now_unix_seconds: i64,
) -> rusqlite::Result<Vec<ReminderStateDto>> {
    let occurred_at = current_timestamp(connection, now_unix_seconds)?;
    let reminder_states = ReminderType::ALL
        .into_iter()
        .map(|reminder_type| {
            repositories
                .reminder_state()
                .get(connection, reminder_type)?
                .ok_or(rusqlite::Error::QueryReturnedNoRows)
        })
        .collect::<rusqlite::Result<Vec<_>>>()?;
    let pause_anchor = reminder_states
        .iter()
        .filter(|reminder_state| reminder_state.is_paused)
        .filter_map(|reminder_state| reminder_state.paused_until.as_deref())
        .filter(|paused_until| *paused_until > occurred_at.as_str())
        .max()
        .unwrap_or(occurred_at.as_str());
    let paused_until = offset_timestamp(connection, pause_anchor, minutes)?;

    reminder_states
        .into_iter()
        .map(|mut reminder_state| {
            reminder_state.is_paused = true;
            reminder_state.paused_until = Some(paused_until.clone());
            reminder_state.updated_at = occurred_at.clone();

            repositories
                .reminder_state()
                .update(connection, &reminder_state)
        })
        .collect()
}

fn apply_resume_all(
    connection: &Connection,
    repositories: &RepositorySet,
    now_unix_seconds: i64,
) -> rusqlite::Result<Vec<ReminderStateDto>> {
    let occurred_at = current_timestamp(connection, now_unix_seconds)?;

    ReminderType::ALL
        .into_iter()
        .map(|reminder_type| {
            let Some(mut reminder_state) = repositories
                .reminder_state()
                .get(connection, reminder_type)?
            else {
                return Err(rusqlite::Error::QueryReturnedNoRows);
            };

            reminder_state.is_paused = false;
            reminder_state.paused_until = None;
            reminder_state.updated_at = occurred_at.clone();

            if reminder_state
                .snooze_until
                .as_deref()
                .is_some_and(|snooze_until| snooze_until > occurred_at.as_str())
            {
                reminder_state.next_due_at = reminder_state.snooze_until.clone();
            }

            repositories
                .reminder_state()
                .update(connection, &reminder_state)
        })
        .collect()
}

fn apply_startup_schedule_session(
    connection: &Connection,
    repositories: &RepositorySet,
    now_unix_seconds: i64,
) -> rusqlite::Result<Vec<ReminderStateDto>> {
    let settings = repositories.settings().get(connection)?;

    ReminderType::ALL
        .into_iter()
        .map(|reminder_type| {
            let Some(mut reminder_state) = repositories
                .reminder_state()
                .get(connection, reminder_type)?
            else {
                return Err(rusqlite::Error::QueryReturnedNoRows);
            };
            let interval_minutes = interval_minutes_for(&settings, reminder_type);
            let (schedule_anchor_at, next_due_at) =
                current_and_offset_timestamps(connection, now_unix_seconds, interval_minutes)?;

            reminder_state.schedule_anchor_at = Some(schedule_anchor_at.clone());
            reminder_state.last_reminded_at = None;
            reminder_state.next_due_at = Some(next_due_at);
            reminder_state.is_paused = false;
            reminder_state.paused_until = None;
            reminder_state.last_snoozed_at = None;
            reminder_state.snooze_until = None;
            reminder_state.updated_at = schedule_anchor_at;

            repositories
                .reminder_state()
                .update(connection, &reminder_state)
        })
        .collect()
}

fn interval_minutes_for(settings: &SettingsDto, reminder_type: ReminderType) -> i64 {
    match reminder_type {
        ReminderType::Water => settings.water_interval_minutes,
        ReminderType::Break => settings.break_interval_minutes,
    }
}

fn current_timestamp(connection: &Connection, now_unix_seconds: i64) -> rusqlite::Result<String> {
    connection.query_row(
        "SELECT strftime('%Y-%m-%dT%H:%M:%SZ', ?1, 'unixepoch')",
        [now_unix_seconds],
        |row| row.get(0),
    )
}

fn current_and_offset_timestamps(
    connection: &Connection,
    now_unix_seconds: i64,
    offset_minutes: i64,
) -> rusqlite::Result<(String, String)> {
    connection.query_row(
        "SELECT
            strftime('%Y-%m-%dT%H:%M:%SZ', ?1, 'unixepoch'),
            strftime('%Y-%m-%dT%H:%M:%SZ', ?1, 'unixepoch', '+' || ?2 || ' minutes')",
        params![now_unix_seconds, offset_minutes],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
}

fn offset_timestamp(
    connection: &Connection,
    timestamp: &str,
    offset_minutes: i64,
) -> rusqlite::Result<String> {
    connection.query_row(
        "SELECT strftime('%Y-%m-%dT%H:%M:%SZ', ?1, '+' || ?2 || ' minutes')",
        params![timestamp, offset_minutes],
        |row| row.get(0),
    )
}

fn system_time_to_unix_seconds(timestamp: SystemTime) -> Result<i64, String> {
    let duration_since_epoch = timestamp
        .duration_since(UNIX_EPOCH)
        .map_err(|error| error.to_string())?;

    i64::try_from(duration_since_epoch.as_secs()).map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::{
        apply_completion_log, apply_pause_all, apply_resume_all, apply_snooze,
        apply_startup_schedule_session,
    };
    use crate::db::{migrations::MigrationRunner, repositories::RepositorySet};
    use crate::domain::{
        LogAction, LogSource, ReminderHistoryAction, ReminderHistoryStatus, ReminderType,
    };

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
                ('water', '2026-01-01T09:00:00Z', '2026-01-01T09:00:00Z', '2026-01-01T09:40:00Z', '2026-01-01T10:10:00Z', 0, NULL, '2026-01-01T09:50:00Z', '2026-01-01T10:10:00Z', '2026-01-01T09:50:00Z'),
                ('break', '2026-01-01T09:00:00Z', '2026-01-01T09:00:00Z', NULL, '2026-01-01T10:00:00Z', 0, NULL, NULL, NULL, '2026-01-01T09:00:00Z');",
        )?;

        Ok(connection)
    }

    #[test]
    fn apply_completion_log_should_update_water_state_and_backfill_latest_shown_reminder(
    ) -> rusqlite::Result<()> {
        let connection = setup_connection()?;
        let repositories = RepositorySet::new();

        repositories.reminder_history().insert_shown(
            &connection,
            ReminderType::Water,
            "2026-01-01T09:30:00Z",
        )?;
        let shown_reminder = repositories.reminder_history().insert_shown(
            &connection,
            ReminderType::Water,
            "2026-01-01T09:55:00Z",
        )?;

        let updated = apply_completion_log(
            &connection,
            &repositories,
            ReminderType::Water,
            LogSource::Manual,
            1_767_261_600,
        )?;

        let logs = repositories
            .activity_logs()
            .list_recent(&connection, 10, 0)?;
        let reminders = repositories
            .reminder_history()
            .list_recent(&connection, 10, 0)?;

        assert_eq!(updated.reminder_type, ReminderType::Water);
        assert_eq!(
            updated.last_completed_at.as_deref(),
            Some("2026-01-01T10:00:00Z")
        );
        assert_eq!(
            updated.schedule_anchor_at.as_deref(),
            Some("2026-01-01T10:00:00Z")
        );
        assert_eq!(
            updated.last_reminded_at.as_deref(),
            Some("2026-01-01T09:40:00Z")
        );
        assert_eq!(updated.next_due_at.as_deref(), Some("2026-01-01T10:45:00Z"));
        assert_eq!(updated.last_snoozed_at, None);
        assert_eq!(updated.snooze_until, None);
        assert_eq!(updated.updated_at, "2026-01-01T10:00:00Z");

        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0].reminder_type, ReminderType::Water);
        assert_eq!(logs[0].action, LogAction::Completed);
        assert_eq!(logs[0].source, LogSource::Manual);
        assert_eq!(logs[0].occurred_at, "2026-01-01T10:00:00Z");
        assert_eq!(logs[0].related_reminder_id, Some(shown_reminder.id));

        assert_eq!(reminders.len(), 2);
        assert_eq!(reminders[0].id, shown_reminder.id);
        assert_eq!(reminders[0].status, ReminderHistoryStatus::Acted);
        assert_eq!(
            reminders[0].action_taken,
            Some(ReminderHistoryAction::Completed)
        );
        assert_eq!(
            reminders[0].action_taken_at.as_deref(),
            Some("2026-01-01T10:00:00Z")
        );
        assert_eq!(reminders[1].status, ReminderHistoryStatus::Shown);

        Ok(())
    }

    #[test]
    fn apply_completion_log_should_update_break_state_without_open_reminder() -> rusqlite::Result<()>
    {
        let connection = setup_connection()?;
        let repositories = RepositorySet::new();

        let updated = apply_completion_log(
            &connection,
            &repositories,
            ReminderType::Break,
            LogSource::Tray,
            1_767_261_600,
        )?;

        let logs = repositories
            .activity_logs()
            .list_recent(&connection, 10, 0)?;
        let reminders = repositories
            .reminder_history()
            .list_recent(&connection, 10, 0)?;

        assert_eq!(updated.reminder_type, ReminderType::Break);
        assert_eq!(
            updated.last_completed_at.as_deref(),
            Some("2026-01-01T10:00:00Z")
        );
        assert_eq!(
            updated.schedule_anchor_at.as_deref(),
            Some("2026-01-01T10:00:00Z")
        );
        assert_eq!(updated.next_due_at.as_deref(), Some("2026-01-01T11:00:00Z"));
        assert_eq!(updated.last_snoozed_at, None);
        assert_eq!(updated.snooze_until, None);
        assert_eq!(updated.updated_at, "2026-01-01T10:00:00Z");

        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0].reminder_type, ReminderType::Break);
        assert_eq!(logs[0].action, LogAction::Completed);
        assert_eq!(logs[0].source, LogSource::Tray);
        assert_eq!(logs[0].occurred_at, "2026-01-01T10:00:00Z");
        assert_eq!(logs[0].related_reminder_id, None);

        assert!(reminders.is_empty());

        Ok(())
    }

    #[test]
    fn apply_snooze_should_update_state_and_backfill_latest_shown_reminder_without_changing_last_completed_at(
    ) -> rusqlite::Result<()> {
        let connection = setup_connection()?;
        let repositories = RepositorySet::new();

        repositories.reminder_history().insert_shown(
            &connection,
            ReminderType::Water,
            "2026-01-01T09:30:00Z",
        )?;
        let shown_reminder = repositories.reminder_history().insert_shown(
            &connection,
            ReminderType::Water,
            "2026-01-01T09:55:00Z",
        )?;

        let updated = apply_snooze(
            &connection,
            &repositories,
            ReminderType::Water,
            15,
            LogSource::ReminderWindow,
            1_767_261_600,
        )?;

        let logs = repositories
            .activity_logs()
            .list_recent(&connection, 10, 0)?;
        let reminders = repositories
            .reminder_history()
            .list_recent(&connection, 10, 0)?;

        assert_eq!(updated.reminder_type, ReminderType::Water);
        assert_eq!(
            updated.last_completed_at.as_deref(),
            Some("2026-01-01T09:00:00Z")
        );
        assert_eq!(
            updated.schedule_anchor_at.as_deref(),
            Some("2026-01-01T09:00:00Z")
        );
        assert_eq!(
            updated.last_reminded_at.as_deref(),
            Some("2026-01-01T09:40:00Z")
        );
        assert_eq!(updated.next_due_at.as_deref(), Some("2026-01-01T10:15:00Z"));
        assert_eq!(
            updated.last_snoozed_at.as_deref(),
            Some("2026-01-01T10:00:00Z")
        );
        assert_eq!(
            updated.snooze_until.as_deref(),
            Some("2026-01-01T10:15:00Z")
        );
        assert_eq!(updated.updated_at, "2026-01-01T10:00:00Z");

        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0].reminder_type, ReminderType::Water);
        assert_eq!(logs[0].action, LogAction::Snoozed);
        assert_eq!(logs[0].source, LogSource::ReminderWindow);
        assert_eq!(logs[0].occurred_at, "2026-01-01T10:00:00Z");
        assert_eq!(logs[0].related_reminder_id, Some(shown_reminder.id));

        assert_eq!(reminders.len(), 2);
        assert_eq!(reminders[0].id, shown_reminder.id);
        assert_eq!(reminders[0].status, ReminderHistoryStatus::Acted);
        assert_eq!(
            reminders[0].action_taken,
            Some(ReminderHistoryAction::Snoozed)
        );
        assert_eq!(
            reminders[0].action_taken_at.as_deref(),
            Some("2026-01-01T10:00:00Z")
        );
        assert_eq!(reminders[1].status, ReminderHistoryStatus::Shown);

        Ok(())
    }

    #[test]
    fn apply_snooze_should_update_state_without_open_reminder() -> rusqlite::Result<()> {
        let connection = setup_connection()?;
        let repositories = RepositorySet::new();

        let updated = apply_snooze(
            &connection,
            &repositories,
            ReminderType::Break,
            5,
            LogSource::Notification,
            1_767_261_600,
        )?;

        let logs = repositories
            .activity_logs()
            .list_recent(&connection, 10, 0)?;
        let reminders = repositories
            .reminder_history()
            .list_recent(&connection, 10, 0)?;

        assert_eq!(updated.reminder_type, ReminderType::Break);
        assert_eq!(
            updated.last_completed_at.as_deref(),
            Some("2026-01-01T09:00:00Z")
        );
        assert_eq!(
            updated.schedule_anchor_at.as_deref(),
            Some("2026-01-01T09:00:00Z")
        );
        assert_eq!(updated.next_due_at.as_deref(), Some("2026-01-01T10:05:00Z"));
        assert_eq!(
            updated.last_snoozed_at.as_deref(),
            Some("2026-01-01T10:00:00Z")
        );
        assert_eq!(
            updated.snooze_until.as_deref(),
            Some("2026-01-01T10:05:00Z")
        );
        assert_eq!(updated.updated_at, "2026-01-01T10:00:00Z");

        assert_eq!(logs.len(), 1);
        assert_eq!(logs[0].reminder_type, ReminderType::Break);
        assert_eq!(logs[0].action, LogAction::Snoozed);
        assert_eq!(logs[0].source, LogSource::Notification);
        assert_eq!(logs[0].occurred_at, "2026-01-01T10:00:00Z");
        assert_eq!(logs[0].related_reminder_id, None);

        assert!(reminders.is_empty());

        Ok(())
    }

    #[test]
    fn apply_pause_all_should_set_pause_state_for_both_reminders_without_overwriting_snooze(
    ) -> rusqlite::Result<()> {
        let connection = setup_connection()?;
        let repositories = RepositorySet::new();

        let updated_states = apply_pause_all(&connection, &repositories, 30, 1_767_261_600)?;
        let water_state = repositories
            .reminder_state()
            .get(&connection, ReminderType::Water)?
            .ok_or(rusqlite::Error::QueryReturnedNoRows)?;
        let break_state = repositories
            .reminder_state()
            .get(&connection, ReminderType::Break)?
            .ok_or(rusqlite::Error::QueryReturnedNoRows)?;

        assert_eq!(updated_states.len(), 2);
        assert!(water_state.is_paused);
        assert_eq!(
            water_state.paused_until.as_deref(),
            Some("2026-01-01T10:30:00Z")
        );
        assert_eq!(
            water_state.snooze_until.as_deref(),
            Some("2026-01-01T10:10:00Z")
        );
        assert_eq!(updated_states[0], water_state);
        assert!(break_state.is_paused);
        assert_eq!(
            break_state.paused_until.as_deref(),
            Some("2026-01-01T10:30:00Z")
        );
        assert_eq!(break_state.snooze_until, None);
        assert_eq!(updated_states[1], break_state);

        Ok(())
    }

    #[test]
    fn apply_pause_all_should_extend_an_active_pause_window_for_both_reminders(
    ) -> rusqlite::Result<()> {
        let connection = setup_connection()?;
        let repositories = RepositorySet::new();

        apply_pause_all(&connection, &repositories, 30, 1_767_261_600)?;
        let updated_states = apply_pause_all(&connection, &repositories, 30, 1_767_262_200)?;
        let water_state = repositories
            .reminder_state()
            .get(&connection, ReminderType::Water)?
            .ok_or(rusqlite::Error::QueryReturnedNoRows)?;
        let break_state = repositories
            .reminder_state()
            .get(&connection, ReminderType::Break)?
            .ok_or(rusqlite::Error::QueryReturnedNoRows)?;

        assert_eq!(updated_states.len(), 2);
        assert!(water_state.is_paused);
        assert_eq!(
            water_state.paused_until.as_deref(),
            Some("2026-01-01T11:00:00Z")
        );
        assert_eq!(water_state.updated_at, "2026-01-01T10:10:00Z");
        assert_eq!(updated_states[0], water_state);
        assert!(break_state.is_paused);
        assert_eq!(
            break_state.paused_until.as_deref(),
            Some("2026-01-01T11:00:00Z")
        );
        assert_eq!(break_state.updated_at, "2026-01-01T10:10:00Z");
        assert_eq!(updated_states[1], break_state);

        Ok(())
    }

    #[test]
    fn apply_resume_all_should_clear_pause_and_restore_active_snooze_due_time(
    ) -> rusqlite::Result<()> {
        let connection = setup_connection()?;
        let repositories = RepositorySet::new();

        apply_pause_all(&connection, &repositories, 30, 1_767_261_600)?;
        let updated_states = apply_resume_all(&connection, &repositories, 1_767_262_200)?;
        let water_state = repositories
            .reminder_state()
            .get(&connection, ReminderType::Water)?
            .ok_or(rusqlite::Error::QueryReturnedNoRows)?;
        let break_state = repositories
            .reminder_state()
            .get(&connection, ReminderType::Break)?
            .ok_or(rusqlite::Error::QueryReturnedNoRows)?;

        assert_eq!(updated_states.len(), 2);
        assert!(!water_state.is_paused);
        assert_eq!(water_state.paused_until, None);
        assert_eq!(
            water_state.next_due_at.as_deref(),
            Some("2026-01-01T10:10:00Z")
        );
        assert_eq!(updated_states[0], water_state);
        assert!(!break_state.is_paused);
        assert_eq!(break_state.paused_until, None);
        assert_eq!(
            break_state.next_due_at.as_deref(),
            Some("2026-01-01T10:00:00Z")
        );
        assert_eq!(updated_states[1], break_state);

        Ok(())
    }

    #[test]
    fn apply_startup_schedule_session_should_reset_due_times_without_touching_completion_history(
    ) -> rusqlite::Result<()> {
        let connection = setup_connection()?;
        let repositories = RepositorySet::new();

        apply_pause_all(&connection, &repositories, 30, 1_767_261_600)?;

        let updated_states =
            apply_startup_schedule_session(&connection, &repositories, 1_767_261_900)?;
        let water_state = repositories
            .reminder_state()
            .get(&connection, ReminderType::Water)?
            .ok_or(rusqlite::Error::QueryReturnedNoRows)?;
        let break_state = repositories
            .reminder_state()
            .get(&connection, ReminderType::Break)?
            .ok_or(rusqlite::Error::QueryReturnedNoRows)?;

        assert_eq!(updated_states.len(), 2);
        assert_eq!(updated_states[0], water_state);
        assert_eq!(updated_states[1], break_state);
        assert_eq!(
            water_state.last_completed_at.as_deref(),
            Some("2026-01-01T09:00:00Z")
        );
        assert_eq!(
            water_state.schedule_anchor_at.as_deref(),
            Some("2026-01-01T10:05:00Z")
        );
        assert_eq!(water_state.last_reminded_at, None);
        assert_eq!(
            water_state.next_due_at.as_deref(),
            Some("2026-01-01T10:50:00Z")
        );
        assert!(!water_state.is_paused);
        assert_eq!(water_state.paused_until, None);
        assert_eq!(water_state.last_snoozed_at, None);
        assert_eq!(water_state.snooze_until, None);
        assert_eq!(water_state.updated_at, "2026-01-01T10:05:00Z");
        assert_eq!(
            break_state.last_completed_at.as_deref(),
            Some("2026-01-01T09:00:00Z")
        );
        assert_eq!(
            break_state.schedule_anchor_at.as_deref(),
            Some("2026-01-01T10:05:00Z")
        );
        assert_eq!(break_state.last_reminded_at, None);
        assert_eq!(
            break_state.next_due_at.as_deref(),
            Some("2026-01-01T11:05:00Z")
        );
        assert!(!break_state.is_paused);
        assert_eq!(break_state.paused_until, None);
        assert_eq!(break_state.last_snoozed_at, None);
        assert_eq!(break_state.snooze_until, None);
        assert_eq!(break_state.updated_at, "2026-01-01T10:05:00Z");

        Ok(())
    }
}

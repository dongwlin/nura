use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::{params, Connection};
use tauri::{AppHandle, Runtime, State};

use crate::commands::desktop::dismiss_active_reminder;
use crate::db::repositories::RepositorySet;
use crate::domain::{ReminderStateDto, ReminderType, SettingsDto, UpdateSettingsInput};
use crate::state::app_state::AppState;

#[tauri::command]
pub fn get_settings(app: AppHandle, state: State<'_, AppState>) -> Result<SettingsDto, String> {
    sync_autostart_setting_mirror(state.inner(), &app, "loading settings")
}

#[tauri::command]
pub fn update_settings(
    app: AppHandle,
    state: State<'_, AppState>,
    input: UpdateSettingsInput,
) -> Result<SettingsDto, String> {
    let previous_settings =
        sync_autostart_setting_mirror(state.inner(), &app, "preparing settings update")?;
    let actual_auto_start_enabled = apply_system_autostart_update(
        state.inner(),
        &app,
        input.auto_start_enabled,
        previous_settings.auto_start_enabled,
    );
    let now_unix_seconds = system_time_to_unix_seconds(state.clock().now())?;
    let mut persisted_input = input;
    persisted_input.auto_start_enabled = actual_auto_start_enabled;

    state
        .database()
        .with_transaction(|connection, repositories| {
            apply_settings_update(connection, repositories, &persisted_input, now_unix_seconds)
        })
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn clear_all_data(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    clear_all_data_action(&app, state.inner())
}

#[tauri::command]
pub fn clear_today_data(app: AppHandle, state: State<'_, AppState>) -> Result<(), String> {
    clear_today_data_action(&app, state.inner())
}

pub fn clear_all_data_action<R: Runtime>(
    app: &AppHandle<R>,
    app_state: &AppState,
) -> Result<(), String> {
    app_state
        .database()
        .with_transaction(|connection, repositories| apply_clear_all_data(connection, repositories))
        .map_err(|error| error.to_string())?;

    dismiss_active_reminder(app);

    Ok(())
}

pub fn clear_today_data_action<R: Runtime>(
    app: &AppHandle<R>,
    app_state: &AppState,
) -> Result<(), String> {
    let now_unix_seconds = system_time_to_unix_seconds(app_state.clock().now())?;

    app_state
        .database()
        .with_transaction(|connection, repositories| {
            apply_clear_today_data(connection, repositories, now_unix_seconds)
        })
        .map_err(|error| error.to_string())?;

    dismiss_active_reminder(app);

    Ok(())
}

pub fn sync_autostart_setting_mirror<R: Runtime>(
    app_state: &AppState,
    app: &AppHandle<R>,
    context: &str,
) -> Result<SettingsDto, String> {
    let settings = app_state
        .database()
        .with_connection(|connection, repositories| repositories.settings().get(connection))
        .map_err(|error| error.to_string())?;

    sync_autostart_setting_mirror_from_db(app_state, app, settings, context)
}

fn sync_autostart_setting_mirror_from_db<R: Runtime>(
    app_state: &AppState,
    app: &AppHandle<R>,
    settings: SettingsDto,
    context: &str,
) -> Result<SettingsDto, String> {
    let system_auto_start_enabled = match app_state.services().autostart().is_enabled(app) {
        Ok(enabled) => enabled,
        Err(error) => {
            eprintln!("failed to read system autostart state while {context}: {error}");
            return Ok(settings);
        }
    };

    if settings.auto_start_enabled == system_auto_start_enabled {
        return Ok(settings);
    }

    let now_unix_seconds = system_time_to_unix_seconds(app_state.clock().now())?;

    app_state
        .database()
        .with_transaction(|connection, repositories| {
            repositories.settings().update_auto_start_enabled(
                connection,
                system_auto_start_enabled,
                now_unix_seconds,
            )
        })
        .map_err(|error| error.to_string())
}

fn apply_clear_all_data(
    connection: &Connection,
    repositories: &RepositorySet,
) -> rusqlite::Result<()> {
    repositories.activity_logs().delete_all(connection)?;
    repositories.reminder_history().delete_all(connection)?;

    Ok(())
}

fn apply_clear_today_data(
    connection: &Connection,
    repositories: &RepositorySet,
    now_unix_seconds: i64,
) -> rusqlite::Result<()> {
    repositories
        .activity_logs()
        .delete_today(connection, now_unix_seconds)?;
    repositories
        .reminder_history()
        .delete_today(connection, now_unix_seconds)?;
    repositories
        .reminder_state()
        .clear_last_completed_today(connection, now_unix_seconds)?;

    Ok(())
}

fn apply_system_autostart_update<R: Runtime>(
    app_state: &AppState,
    app: &AppHandle<R>,
    requested_enabled: bool,
    fallback_enabled: bool,
) -> bool {
    let update_result = if requested_enabled {
        app_state.services().autostart().enable(app)
    } else {
        app_state.services().autostart().disable(app)
    };

    if let Err(error) = update_result {
        let action = if requested_enabled {
            "enable"
        } else {
            "disable"
        };
        eprintln!("failed to {action} system autostart: {error}");
    }

    match app_state.services().autostart().is_enabled(app) {
        Ok(enabled) => enabled,
        Err(error) => {
            eprintln!("failed to read system autostart state after update: {error}");
            fallback_enabled
        }
    }
}

fn apply_settings_update(
    connection: &Connection,
    repositories: &RepositorySet,
    input: &UpdateSettingsInput,
    now_unix_seconds: i64,
) -> rusqlite::Result<SettingsDto> {
    let previous_settings = repositories.settings().get(connection)?;
    let settings = repositories
        .settings()
        .update(connection, input, now_unix_seconds)?;
    let now_rfc3339 = settings.updated_at.clone();

    if settings.water_interval_minutes != previous_settings.water_interval_minutes {
        recalculate_reminder_state(
            connection,
            repositories,
            ReminderType::Water,
            settings.water_interval_minutes,
            &now_rfc3339,
            now_unix_seconds,
        )?;
    }

    if settings.break_interval_minutes != previous_settings.break_interval_minutes {
        recalculate_reminder_state(
            connection,
            repositories,
            ReminderType::Break,
            settings.break_interval_minutes,
            &now_rfc3339,
            now_unix_seconds,
        )?;
    }

    Ok(settings)
}

fn recalculate_reminder_state(
    connection: &Connection,
    repositories: &RepositorySet,
    reminder_type: ReminderType,
    interval_minutes: i64,
    now_rfc3339: &str,
    now_unix_seconds: i64,
) -> rusqlite::Result<ReminderStateDto> {
    let Some(mut state) = repositories
        .reminder_state()
        .get(connection, reminder_type)?
    else {
        return Err(rusqlite::Error::QueryReturnedNoRows);
    };

    state.next_due_at = determine_next_due_at(
        connection,
        &state,
        interval_minutes,
        now_rfc3339,
        now_unix_seconds,
    )?;
    state.updated_at = now_rfc3339.to_string();

    repositories.reminder_state().update(connection, &state)
}

fn determine_next_due_at(
    connection: &Connection,
    state: &ReminderStateDto,
    interval_minutes: i64,
    now_rfc3339: &str,
    now_unix_seconds: i64,
) -> rusqlite::Result<Option<String>> {
    if let Some(snooze_until) = state.snooze_until.as_deref() {
        if snooze_until > now_rfc3339 {
            return Ok(Some(snooze_until.to_string()));
        }
    }

    let Some(recalculated_due_at) =
        add_minutes_to_timestamp(connection, scheduling_anchor_at(state), interval_minutes)?
    else {
        return Ok(None);
    };

    if recalculated_due_at.as_str() < now_rfc3339 && !is_pause_active(state, now_rfc3339) {
        return recovery_due_at(connection, now_unix_seconds).map(Some);
    }

    Ok(Some(recalculated_due_at))
}

fn is_pause_active(state: &ReminderStateDto, now_rfc3339: &str) -> bool {
    if !state.is_paused {
        return false;
    }

    match state.paused_until.as_deref() {
        Some(paused_until) => paused_until > now_rfc3339,
        None => true,
    }
}

fn scheduling_anchor_at(state: &ReminderStateDto) -> Option<&str> {
    state
        .schedule_anchor_at
        .as_deref()
        .or(state.last_completed_at.as_deref())
}

fn add_minutes_to_timestamp(
    connection: &Connection,
    timestamp: Option<&str>,
    interval_minutes: i64,
) -> rusqlite::Result<Option<String>> {
    let Some(timestamp) = timestamp else {
        return Ok(None);
    };

    connection.query_row(
        "SELECT strftime('%Y-%m-%dT%H:%M:%SZ', ?1, '+' || ?2 || ' minutes')",
        params![timestamp, interval_minutes],
        |row| row.get(0),
    )
}

fn recovery_due_at(connection: &Connection, now_unix_seconds: i64) -> rusqlite::Result<String> {
    connection.query_row(
        "SELECT strftime('%Y-%m-%dT%H:%M:%SZ', ?1, 'unixepoch', '+1 minute')",
        [now_unix_seconds],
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
    use rusqlite::{params, Connection};

    use super::{
        add_minutes_to_timestamp, apply_clear_all_data, apply_clear_today_data,
        apply_settings_update, determine_next_due_at,
    };
    use crate::db::{
        migrations::MigrationRunner,
        repositories::{NewActivityLog, RepositorySet},
    };
    use crate::domain::{
        LogAction, LogSource, ReminderHistoryStatus, ReminderStateDto, ReminderType,
        UpdateSettingsInput,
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
                ('water', '2026-01-01T09:00:00Z', '2026-01-01T09:00:00Z', NULL, '2026-01-01T09:45:00Z', 0, NULL, NULL, NULL, '2026-01-01T09:00:00Z'),
                ('break', '2026-01-01T09:00:00Z', '2026-01-01T09:00:00Z', NULL, '2026-01-01T10:00:00Z', 0, NULL, NULL, NULL, '2026-01-01T09:00:00Z');",
        )?;

        Ok(connection)
    }

    #[test]
    fn add_minutes_to_timestamp_should_shift_rfc3339_timestamp() -> rusqlite::Result<()> {
        let connection = setup_connection()?;

        let shifted = add_minutes_to_timestamp(&connection, Some("2026-01-01T09:00:00Z"), 90)?;

        assert_eq!(shifted.as_deref(), Some("2026-01-01T10:30:00Z"));

        Ok(())
    }

    #[test]
    fn determine_next_due_at_should_schedule_gentle_recovery_for_overdue_interval(
    ) -> rusqlite::Result<()> {
        let connection = setup_connection()?;
        let overdue_state = ReminderStateDto {
            reminder_type: ReminderType::Water,
            last_completed_at: Some("2026-01-01T09:00:00Z".to_string()),
            schedule_anchor_at: Some("2026-01-01T09:00:00Z".to_string()),
            last_reminded_at: None,
            next_due_at: Some("2026-01-01T09:45:00Z".to_string()),
            is_paused: false,
            paused_until: None,
            last_snoozed_at: None,
            snooze_until: None,
            updated_at: "2026-01-01T09:00:00Z".to_string(),
        };

        let due_at = determine_next_due_at(
            &connection,
            &overdue_state,
            15,
            "2026-01-01T10:00:00Z",
            1_767_261_600,
        )?;

        assert_eq!(due_at.as_deref(), Some("2026-01-01T10:01:00Z"));

        Ok(())
    }

    #[test]
    fn determine_next_due_at_should_keep_active_snooze_deadline() -> rusqlite::Result<()> {
        let connection = setup_connection()?;
        let snoozed_state = ReminderStateDto {
            reminder_type: ReminderType::Water,
            last_completed_at: Some("2026-01-01T09:00:00Z".to_string()),
            schedule_anchor_at: Some("2026-01-01T09:00:00Z".to_string()),
            last_reminded_at: None,
            next_due_at: Some("2026-01-01T09:45:00Z".to_string()),
            is_paused: false,
            paused_until: None,
            last_snoozed_at: Some("2026-01-01T09:50:00Z".to_string()),
            snooze_until: Some("2026-01-01T10:10:00Z".to_string()),
            updated_at: "2026-01-01T09:50:00Z".to_string(),
        };

        let due_at = determine_next_due_at(
            &connection,
            &snoozed_state,
            15,
            "2026-01-01T10:00:00Z",
            1_767_261_600,
        )?;

        assert_eq!(due_at.as_deref(), Some("2026-01-01T10:10:00Z"));

        Ok(())
    }

    #[test]
    fn apply_settings_update_should_recalculate_due_times_with_new_intervals(
    ) -> rusqlite::Result<()> {
        let connection = setup_connection()?;
        let repositories = RepositorySet::new();
        let input = UpdateSettingsInput {
            water_interval_minutes: 90,
            break_interval_minutes: 60,
            water_enabled: true,
            break_enabled: true,
            quiet_hours_enabled: false,
            quiet_start_time: "23:00".to_string(),
            quiet_end_time: "07:30".to_string(),
            idle_pause_enabled: true,
            idle_threshold_minutes: 15,
            auto_start_enabled: false,
            reminder_sound_enabled: false,
        };

        let settings = apply_settings_update(&connection, &repositories, &input, 1_767_261_600)?;
        let water_state = repositories
            .reminder_state()
            .get(&connection, ReminderType::Water)?
            .ok_or(rusqlite::Error::QueryReturnedNoRows)?;
        let break_state = repositories
            .reminder_state()
            .get(&connection, ReminderType::Break)?
            .ok_or(rusqlite::Error::QueryReturnedNoRows)?;

        assert_eq!(settings.water_interval_minutes, 90);
        assert_eq!(settings.break_interval_minutes, 60);
        assert!(!settings.quiet_hours_enabled);
        assert!(!settings.auto_start_enabled);
        assert!(!settings.reminder_sound_enabled);
        assert_eq!(settings.updated_at, "2026-01-01T10:00:00Z");
        assert_eq!(
            water_state.next_due_at.as_deref(),
            Some("2026-01-01T10:30:00Z")
        );
        assert_eq!(
            break_state.next_due_at.as_deref(),
            Some("2026-01-01T10:00:00Z")
        );
        assert_eq!(water_state.updated_at, "2026-01-01T10:00:00Z");
        assert_eq!(break_state.updated_at, "2026-01-01T09:00:00Z");

        Ok(())
    }

    #[test]
    fn apply_clear_all_data_should_remove_logs_and_history_but_keep_settings_and_state(
    ) -> rusqlite::Result<()> {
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
        connection.execute(
            "INSERT INTO reminder_history (type, triggered_at, status, action_taken, action_taken_at)
             VALUES (?1, ?2, ?3, NULL, NULL)",
            params![
                ReminderType::Water.as_str(),
                "2026-01-01T09:04:00Z",
                ReminderHistoryStatus::Shown.as_str(),
            ],
        )?;

        apply_clear_all_data(&connection, &repositories)?;

        assert!(repositories
            .activity_logs()
            .list_recent(&connection, 10, 0)?
            .is_empty());
        assert!(repositories
            .reminder_history()
            .list_recent(&connection, 10, 0)?
            .is_empty());
        assert_eq!(
            repositories
                .settings()
                .get(&connection)?
                .water_interval_minutes,
            45
        );
        assert!(repositories
            .reminder_state()
            .get(&connection, ReminderType::Water)?
            .is_some());

        Ok(())
    }

    #[test]
    fn apply_clear_today_data_should_remove_only_rows_inside_local_day_window(
    ) -> rusqlite::Result<()> {
        let connection = setup_connection()?;
        let repositories = RepositorySet::new();
        let day_start = connection.query_row(
            "SELECT strftime('%Y-%m-%dT%H:%M:%SZ', date(?1, 'unixepoch', 'localtime'), 'utc')",
            [1_767_261_600],
            |row| row.get::<_, String>(0),
        )?;
        let day_end = connection.query_row(
            "SELECT strftime('%Y-%m-%dT%H:%M:%SZ', date(?1, 'unixepoch', 'localtime', '+1 day'), 'utc')",
            [1_767_261_600],
            |row| row.get::<_, String>(0),
        )?;
        let before_day = connection.query_row(
            "SELECT strftime('%Y-%m-%dT%H:%M:%SZ', ?1, '-1 second')",
            [&day_start],
            |row| row.get::<_, String>(0),
        )?;
        let in_day = connection.query_row(
            "SELECT strftime('%Y-%m-%dT%H:%M:%SZ', ?1, '+60 seconds')",
            [&day_start],
            |row| row.get::<_, String>(0),
        )?;

        connection.execute(
            "UPDATE reminder_state
             SET last_completed_at = ?1,
                 schedule_anchor_at = ?1
             WHERE type = 'water'",
            params![&in_day],
        )?;
        connection.execute(
            "UPDATE reminder_state
             SET last_completed_at = ?1,
                 schedule_anchor_at = ?1
             WHERE type = 'break'",
            params![&before_day],
        )?;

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
        connection.execute(
            "INSERT INTO reminder_history (type, triggered_at, status, action_taken, action_taken_at)
             VALUES (?1, ?2, ?3, NULL, NULL)",
            params![
                ReminderType::Water.as_str(),
                &before_day,
                ReminderHistoryStatus::Shown.as_str(),
            ],
        )?;
        connection.execute(
            "INSERT INTO reminder_history (type, triggered_at, status, action_taken, action_taken_at)
             VALUES (?1, ?2, ?3, NULL, NULL)",
            params![
                ReminderType::Water.as_str(),
                &in_day,
                ReminderHistoryStatus::Shown.as_str(),
            ],
        )?;
        connection.execute(
            "INSERT INTO reminder_history (type, triggered_at, status, action_taken, action_taken_at)
             VALUES (?1, ?2, ?3, NULL, NULL)",
            params![
                ReminderType::Break.as_str(),
                &day_end,
                ReminderHistoryStatus::Shown.as_str(),
            ],
        )?;

        apply_clear_today_data(&connection, &repositories, 1_767_261_600)?;

        let remaining_logs = repositories
            .activity_logs()
            .list_recent(&connection, 10, 0)?;
        let remaining_history = repositories
            .reminder_history()
            .list_recent(&connection, 10, 0)?;

        assert_eq!(remaining_logs.len(), 1);
        assert_eq!(remaining_logs[0].note.as_deref(), Some("before"));
        assert_eq!(remaining_history.len(), 2);
        assert_eq!(remaining_history[0].triggered_at, day_end);
        assert_eq!(remaining_history[1].triggered_at, before_day);
        assert_eq!(
            repositories
                .settings()
                .get(&connection)?
                .water_interval_minutes,
            45
        );

        let water_state = repositories
            .reminder_state()
            .get(&connection, ReminderType::Water)?
            .ok_or(rusqlite::Error::QueryReturnedNoRows)?;
        let break_state = repositories
            .reminder_state()
            .get(&connection, ReminderType::Break)?
            .ok_or(rusqlite::Error::QueryReturnedNoRows)?;

        assert_eq!(water_state.last_completed_at, None);
        assert_eq!(
            water_state.schedule_anchor_at.as_deref(),
            Some(in_day.as_str())
        );
        assert_eq!(
            break_state.last_completed_at.as_deref(),
            Some(before_day.as_str())
        );
        assert_eq!(
            break_state.schedule_anchor_at.as_deref(),
            Some(before_day.as_str())
        );
        assert_eq!(
            water_state.next_due_at.as_deref(),
            Some("2026-01-01T09:45:00Z")
        );
        assert_eq!(
            break_state.next_due_at.as_deref(),
            Some("2026-01-01T10:00:00Z")
        );

        Ok(())
    }
}

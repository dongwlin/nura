use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use rusqlite::Connection;
use tauri::{AppHandle, Runtime};

use crate::db::{repositories::RepositorySet, DatabaseContext};
use crate::domain::{ReminderStateDto, ReminderType, SettingsDto};
use crate::services::idle::{IdleObservation, IdleService};
use crate::state::app_state::AppState;
use crate::utils::SharedClock;

pub struct SchedulerService {
    clock: SharedClock,
    started: AtomicBool,
}

impl SchedulerService {
    pub fn new(clock: SharedClock) -> Self {
        Self {
            clock,
            started: AtomicBool::new(false),
        }
    }

    pub fn clock(&self) -> SharedClock {
        self.clock.clone()
    }

    pub fn start<R: Runtime>(&self, app: AppHandle<R>, app_state: AppState) {
        if self.started.swap(true, Ordering::AcqRel) {
            return;
        }

        run_due_check(&app, &app_state, &self.clock);

        let clock = self.clock();
        if let Err(error) = thread::Builder::new()
            .name("nura-reminder-scheduler".to_string())
            .spawn(move || loop {
                thread::sleep(Duration::from_secs(30));
                run_due_check(&app, &app_state, &clock);
            })
        {
            self.started.store(false, Ordering::Release);
            eprintln!("failed to start reminder scheduler: {error}");
        }
    }
}

fn run_due_check<R: Runtime>(app: &AppHandle<R>, app_state: &AppState, clock: &SharedClock) {
    let services = app_state.services();
    let idle_service = services.idle();

    match collect_due_reminders(app_state.database(), clock, idle_service.as_ref()) {
        Ok(triggered_reminders) => {
            if triggered_reminders.is_empty() {
                return;
            }

            let reminder_service = services.reminder();
            let notification_service = services.notification();
            let sound_service = services.sound();
            let reminder_sound_enabled = load_reminder_sound_enabled(app_state.database());

            for reminder_type in triggered_reminders {
                reminder_service.present_due_reminder(
                    app,
                    notification_service.as_ref(),
                    sound_service.as_ref(),
                    reminder_type,
                    reminder_sound_enabled,
                );
            }
        }
        Err(error) => {
            eprintln!("failed to run reminder due check: {error}");
        }
    }
}

fn load_reminder_sound_enabled(database: &DatabaseContext) -> bool {
    match database.with_connection(|connection, repositories| {
        repositories
            .settings()
            .get(connection)
            .map(|settings| settings.reminder_sound_enabled)
    }) {
        Ok(reminder_sound_enabled) => reminder_sound_enabled,
        Err(error) => {
            eprintln!("failed to read reminder sound setting: {error}");
            true
        }
    }
}

fn collect_due_reminders(
    database: &DatabaseContext,
    clock: &SharedClock,
    idle_service: &IdleService,
) -> rusqlite::Result<Vec<ReminderType>> {
    let now_unix_seconds = system_time_to_unix_seconds(clock.now())?;

    database.with_transaction(|connection, repositories| {
        collect_due_reminders_at(connection, repositories, idle_service, now_unix_seconds)
    })
}

fn collect_due_reminders_at(
    connection: &Connection,
    repositories: &RepositorySet,
    idle_service: &IdleService,
    now_unix_seconds: i64,
) -> rusqlite::Result<Vec<ReminderType>> {
    let settings = repositories.settings().get(connection)?;
    let idle_observation = observe_idle(idle_service, &settings);

    collect_due_reminders_at_with_idle_observation(
        connection,
        repositories,
        &idle_observation,
        now_unix_seconds,
    )
}

fn collect_due_reminders_at_with_idle_observation(
    connection: &Connection,
    repositories: &RepositorySet,
    idle_observation: &IdleObservation,
    now_unix_seconds: i64,
) -> rusqlite::Result<Vec<ReminderType>> {
    let settings = repositories.settings().get(connection)?;
    let now_rfc3339 = current_timestamp(connection, now_unix_seconds)?;
    let reminder_states = repositories.reminder_state().list(connection)?;
    let mut triggered_reminders = Vec::new();

    for mut reminder_state in reminder_states {
        match determine_reminder_check_decision(
            connection,
            &settings,
            &reminder_state,
            idle_observation,
            &now_rfc3339,
            now_unix_seconds,
        )? {
            ReminderCheckDecision::Skip => continue,
            ReminderCheckDecision::ScheduleRecovery(recovery_due_at) => {
                reminder_state.next_due_at = Some(recovery_due_at);
                reminder_state.updated_at = now_rfc3339.clone();
                repositories
                    .reminder_state()
                    .update(connection, &reminder_state)?;
            }
            ReminderCheckDecision::Trigger => {
                repositories.reminder_history().expire_latest_shown(
                    connection,
                    reminder_state.reminder_type,
                    &now_rfc3339,
                )?;
                repositories.reminder_history().insert_shown(
                    connection,
                    reminder_state.reminder_type,
                    &now_rfc3339,
                )?;

                reminder_state.last_reminded_at = Some(now_rfc3339.clone());
                reminder_state.updated_at = now_rfc3339.clone();
                repositories
                    .reminder_state()
                    .update(connection, &reminder_state)?;

                triggered_reminders.push(reminder_state.reminder_type);
            }
        }
    }

    Ok(triggered_reminders)
}

enum ReminderCheckDecision {
    Skip,
    ScheduleRecovery(String),
    Trigger,
}

fn determine_reminder_check_decision(
    connection: &Connection,
    settings: &SettingsDto,
    reminder_state: &ReminderStateDto,
    idle_observation: &IdleObservation,
    now_rfc3339: &str,
    now_unix_seconds: i64,
) -> rusqlite::Result<ReminderCheckDecision> {
    if !reminder_enabled(settings, reminder_state.reminder_type) {
        return Ok(ReminderCheckDecision::Skip);
    }

    if quiet_hours_are_active(connection, settings, now_unix_seconds)? {
        return Ok(ReminderCheckDecision::Skip);
    }

    let Some(next_due_at) = reminder_state.next_due_at.as_deref() else {
        return Ok(ReminderCheckDecision::Skip);
    };

    if idle_pause_is_active(settings, idle_observation) {
        return Ok(ReminderCheckDecision::Skip);
    }

    if pause_is_active(reminder_state, now_rfc3339) {
        return Ok(ReminderCheckDecision::Skip);
    }

    if snooze_is_active(reminder_state, now_rfc3339) {
        return Ok(ReminderCheckDecision::Skip);
    }

    if next_due_at > now_rfc3339 {
        return Ok(ReminderCheckDecision::Skip);
    }

    if should_schedule_quiet_hours_recovery(connection, settings, next_due_at, now_unix_seconds)? {
        return recovery_due_at(connection, now_unix_seconds)
            .map(ReminderCheckDecision::ScheduleRecovery);
    }

    if should_schedule_idle_recovery(idle_observation, next_due_at, now_rfc3339) {
        return recovery_due_at(connection, now_unix_seconds)
            .map(ReminderCheckDecision::ScheduleRecovery);
    }

    if !reminder_has_not_been_triggered_for_current_due_cycle(reminder_state, next_due_at) {
        return Ok(ReminderCheckDecision::Skip);
    }

    Ok(ReminderCheckDecision::Trigger)
}

fn reminder_enabled(settings: &SettingsDto, reminder_type: ReminderType) -> bool {
    match reminder_type {
        ReminderType::Water => settings.water_enabled,
        ReminderType::Break => settings.break_enabled,
    }
}

fn observe_idle(idle_service: &IdleService, settings: &SettingsDto) -> IdleObservation {
    if !settings.idle_pause_enabled {
        return IdleObservation::default();
    }

    idle_service.observe(settings.idle_threshold_minutes)
}

fn idle_pause_is_active(settings: &SettingsDto, idle_observation: &IdleObservation) -> bool {
    settings.idle_pause_enabled && idle_observation.is_idle
}

fn quiet_hours_are_active(
    connection: &Connection,
    settings: &SettingsDto,
    now_unix_seconds: i64,
) -> rusqlite::Result<bool> {
    if !settings.quiet_hours_enabled || settings.quiet_start_time == settings.quiet_end_time {
        return Ok(false);
    }

    connection.query_row(
        "SELECT CASE
            WHEN time(?1) < time(?2) THEN time(?3, 'unixepoch', 'localtime') >= time(?1)
                AND time(?3, 'unixepoch', 'localtime') < time(?2)
            ELSE time(?3, 'unixepoch', 'localtime') >= time(?1)
                OR time(?3, 'unixepoch', 'localtime') < time(?2)
         END",
        rusqlite::params![
            settings.quiet_start_time.as_str(),
            settings.quiet_end_time.as_str(),
            now_unix_seconds,
        ],
        |row| row.get(0),
    )
}

fn latest_quiet_hours_end_before_now(
    connection: &Connection,
    settings: &SettingsDto,
    now_unix_seconds: i64,
) -> rusqlite::Result<Option<String>> {
    if !settings.quiet_hours_enabled || settings.quiet_start_time == settings.quiet_end_time {
        return Ok(None);
    }

    connection
        .query_row(
            "WITH current_local AS (
                SELECT
                    date(?1, 'unixepoch', 'localtime') AS local_date,
                    time(?1, 'unixepoch', 'localtime') AS local_time
            )
            SELECT CASE
                WHEN time(?2) < time(?3) AND local_time >= time(?3) THEN strftime(
                    '%Y-%m-%dT%H:%M:%SZ',
                    local_date || ' ' || ?3,
                    'utc'
                )
                WHEN time(?2) < time(?3) THEN strftime(
                    '%Y-%m-%dT%H:%M:%SZ',
                    date(local_date, '-1 day') || ' ' || ?3,
                    'utc'
                )
                WHEN local_time >= time(?3) THEN strftime(
                    '%Y-%m-%dT%H:%M:%SZ',
                    local_date || ' ' || ?3,
                    'utc'
                )
                ELSE strftime(
                    '%Y-%m-%dT%H:%M:%SZ',
                    date(local_date, '-1 day') || ' ' || ?3,
                    'utc'
                )
            END
            FROM current_local",
            rusqlite::params![
                now_unix_seconds,
                settings.quiet_start_time.as_str(),
                settings.quiet_end_time.as_str(),
            ],
            |row| row.get(0),
        )
        .map(Some)
}

fn should_schedule_quiet_hours_recovery(
    connection: &Connection,
    settings: &SettingsDto,
    due_at: &str,
    now_unix_seconds: i64,
) -> rusqlite::Result<bool> {
    if quiet_hours_are_active(connection, settings, now_unix_seconds)? {
        return Ok(false);
    }

    let Some(latest_quiet_end_at) =
        latest_quiet_hours_end_before_now(connection, settings, now_unix_seconds)?
    else {
        return Ok(false);
    };

    Ok(due_at < latest_quiet_end_at.as_str())
}

fn should_schedule_idle_recovery(
    idle_observation: &IdleObservation,
    due_at: &str,
    now_rfc3339: &str,
) -> bool {
    idle_observation.became_active && due_at <= now_rfc3339
}

fn pause_is_active(reminder_state: &ReminderStateDto, now_rfc3339: &str) -> bool {
    if !reminder_state.is_paused {
        return false;
    }

    match reminder_state.paused_until.as_deref() {
        Some(paused_until) => paused_until > now_rfc3339,
        None => true,
    }
}

fn snooze_is_active(reminder_state: &ReminderStateDto, now_rfc3339: &str) -> bool {
    reminder_state
        .snooze_until
        .as_deref()
        .is_some_and(|snooze_until| snooze_until > now_rfc3339)
}

fn reminder_has_not_been_triggered_for_current_due_cycle(
    reminder_state: &ReminderStateDto,
    next_due_at: &str,
) -> bool {
    match reminder_state.last_reminded_at.as_deref() {
        Some(last_reminded_at) => last_reminded_at < next_due_at,
        None => true,
    }
}

fn current_timestamp(connection: &Connection, now_unix_seconds: i64) -> rusqlite::Result<String> {
    connection.query_row(
        "SELECT strftime('%Y-%m-%dT%H:%M:%SZ', ?1, 'unixepoch')",
        [now_unix_seconds],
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

fn system_time_to_unix_seconds(timestamp: SystemTime) -> rusqlite::Result<i64> {
    let duration_since_epoch = timestamp
        .duration_since(UNIX_EPOCH)
        .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))?;

    i64::try_from(duration_since_epoch.as_secs())
        .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::{
        collect_due_reminders_at_with_idle_observation, current_timestamp,
        latest_quiet_hours_end_before_now, quiet_hours_are_active, IdleObservation,
    };
    use crate::db::{migrations::MigrationRunner, repositories::RepositorySet};
    use crate::domain::{ReminderHistoryStatus, ReminderType};

    const NOW_UNIX_SECONDS: i64 = 1_767_261_600;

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
                last_reminded_at,
                next_due_at,
                is_paused,
                paused_until,
                last_snoozed_at,
                snooze_until,
                updated_at
            ) VALUES
                ('water', '2026-01-01T09:00:00Z', NULL, '2026-01-01T09:45:00Z', 0, NULL, NULL, NULL, '2026-01-01T09:00:00Z'),
                ('break', '2026-01-01T09:00:00Z', NULL, '2026-01-01T10:30:00Z', 0, NULL, NULL, NULL, '2026-01-01T09:00:00Z');",
        )?;

        Ok(connection)
    }

    fn local_timestamp(
        connection: &Connection,
        now_unix_seconds: i64,
        day_offset: i64,
        local_time: &str,
    ) -> rusqlite::Result<String> {
        connection.query_row(
            "SELECT strftime(
                '%Y-%m-%dT%H:%M:%SZ',
                date(?1, 'unixepoch', 'localtime', ?2 || ' days') || ' ' || ?3,
                'utc'
            )",
            rusqlite::params![now_unix_seconds, day_offset, local_time],
            |row| row.get(0),
        )
    }

    fn local_time_of(connection: &Connection, now_unix_seconds: i64) -> rusqlite::Result<String> {
        connection.query_row(
            "SELECT time(?1, 'unixepoch', 'localtime')",
            [now_unix_seconds],
            |row| row.get(0),
        )
    }

    fn shift_timestamp(
        connection: &Connection,
        timestamp: &str,
        seconds: i64,
    ) -> rusqlite::Result<String> {
        connection.query_row(
            "SELECT strftime('%Y-%m-%dT%H:%M:%SZ', ?1, ?2 || ' seconds')",
            rusqlite::params![timestamp, seconds],
            |row| row.get(0),
        )
    }

    fn unix_seconds_of(connection: &Connection, timestamp: &str) -> rusqlite::Result<i64> {
        connection.query_row(
            "SELECT CAST(strftime('%s', ?1) AS INTEGER)",
            [timestamp],
            |row| row.get(0),
        )
    }

    #[test]
    fn collect_due_reminders_at_should_trigger_due_rows_and_persist_history() -> rusqlite::Result<()>
    {
        let connection = setup_connection()?;
        let repositories = RepositorySet::new();

        let triggered = collect_due_reminders_at_with_idle_observation(
            &connection,
            &repositories,
            &IdleObservation::default(),
            NOW_UNIX_SECONDS,
        )?;
        let water_state = repositories
            .reminder_state()
            .get(&connection, ReminderType::Water)?
            .ok_or(rusqlite::Error::QueryReturnedNoRows)?;
        let break_state = repositories
            .reminder_state()
            .get(&connection, ReminderType::Break)?
            .ok_or(rusqlite::Error::QueryReturnedNoRows)?;
        let history = repositories
            .reminder_history()
            .list_recent(&connection, 10, 0)?;

        assert_eq!(triggered, vec![ReminderType::Water]);
        assert_eq!(
            water_state.last_reminded_at.as_deref(),
            Some("2026-01-01T10:00:00Z")
        );
        assert_eq!(water_state.updated_at, "2026-01-01T10:00:00Z");
        assert_eq!(break_state.last_reminded_at, None);
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].reminder_type, ReminderType::Water);
        assert_eq!(history[0].status, ReminderHistoryStatus::Shown);
        assert_eq!(history[0].triggered_at, "2026-01-01T10:00:00Z");

        Ok(())
    }

    #[test]
    fn collect_due_reminders_at_should_skip_disabled_and_blocked_rows() -> rusqlite::Result<()> {
        let connection = setup_connection()?;
        let repositories = RepositorySet::new();

        connection.execute("UPDATE settings SET water_enabled = 0 WHERE id = 1", [])?;
        connection.execute(
            "UPDATE reminder_state
             SET next_due_at = '2026-01-01T10:00:00Z',
                 snooze_until = '2026-01-01T10:05:00Z',
                 updated_at = '2026-01-01T09:55:00Z'
             WHERE type = 'break'",
            [],
        )?;

        let triggered = collect_due_reminders_at_with_idle_observation(
            &connection,
            &repositories,
            &IdleObservation::default(),
            NOW_UNIX_SECONDS,
        )?;
        let history = repositories
            .reminder_history()
            .list_recent(&connection, 10, 0)?;

        assert!(triggered.is_empty());
        assert!(history.is_empty());

        Ok(())
    }

    #[test]
    fn collect_due_reminders_at_should_skip_active_pause() -> rusqlite::Result<()> {
        let connection = setup_connection()?;
        let repositories = RepositorySet::new();

        connection.execute(
            "UPDATE reminder_state
             SET is_paused = 1,
                 paused_until = '2026-01-01T10:30:00Z',
                 next_due_at = '2026-01-01T09:45:00Z'
             WHERE type = 'water'",
            [],
        )?;

        let triggered = collect_due_reminders_at_with_idle_observation(
            &connection,
            &repositories,
            &IdleObservation::default(),
            NOW_UNIX_SECONDS,
        )?;
        let history = repositories
            .reminder_history()
            .list_recent(&connection, 10, 0)?;

        assert!(triggered.is_empty());
        assert!(history.is_empty());

        Ok(())
    }

    #[test]
    fn quiet_hours_are_active_should_support_cross_midnight_ranges() -> rusqlite::Result<()> {
        let connection = setup_connection()?;
        let settings = RepositorySet::new().settings().get(&connection)?;
        let during_quiet = local_timestamp(&connection, NOW_UNIX_SECONDS, 0, "23:30")?;
        let after_quiet = local_timestamp(&connection, NOW_UNIX_SECONDS, 0, "10:00")?;

        assert!(quiet_hours_are_active(
            &connection,
            &settings,
            unix_seconds_of(&connection, &during_quiet)?
        )?);
        assert!(!quiet_hours_are_active(
            &connection,
            &settings,
            unix_seconds_of(&connection, &after_quiet)?
        )?);

        Ok(())
    }

    #[test]
    fn latest_quiet_hours_end_before_now_should_return_previous_cross_midnight_end(
    ) -> rusqlite::Result<()> {
        let connection = setup_connection()?;
        let settings = RepositorySet::new().settings().get(&connection)?;
        let quiet_end_at =
            latest_quiet_hours_end_before_now(&connection, &settings, NOW_UNIX_SECONDS)?;
        let local_time_now = local_time_of(&connection, NOW_UNIX_SECONDS)?;
        let expected_day_offset = if local_time_now.as_str() >= settings.quiet_end_time.as_str() {
            0
        } else {
            -1
        };
        let expected = local_timestamp(
            &connection,
            NOW_UNIX_SECONDS,
            expected_day_offset,
            &settings.quiet_end_time,
        )?;

        assert_eq!(quiet_end_at.as_deref(), Some(expected.as_str()));

        Ok(())
    }

    #[test]
    fn collect_due_reminders_at_should_schedule_single_recovery_after_quiet_hours_end(
    ) -> rusqlite::Result<()> {
        let connection = setup_connection()?;
        let repositories = RepositorySet::new();
        let settings = repositories.settings().get(&connection)?;
        let quiet_end_at =
            latest_quiet_hours_end_before_now(&connection, &settings, NOW_UNIX_SECONDS)?
                .ok_or(rusqlite::Error::QueryReturnedNoRows)?;
        let overdue_due_at = shift_timestamp(&connection, &quiet_end_at, -1_800)?;

        connection.execute(
            "UPDATE reminder_state
             SET next_due_at = ?1
             WHERE type = 'water'",
            [overdue_due_at.as_str()],
        )?;

        let triggered = collect_due_reminders_at_with_idle_observation(
            &connection,
            &repositories,
            &IdleObservation::default(),
            NOW_UNIX_SECONDS,
        )?;
        let water_state = repositories
            .reminder_state()
            .get(&connection, ReminderType::Water)?
            .ok_or(rusqlite::Error::QueryReturnedNoRows)?;
        let history = repositories
            .reminder_history()
            .list_recent(&connection, 10, 0)?;
        let expected_recovery_due_at = current_timestamp(&connection, NOW_UNIX_SECONDS + 60)?;

        assert!(triggered.is_empty());
        assert_eq!(
            water_state.next_due_at.as_deref(),
            Some(expected_recovery_due_at.as_str())
        );
        assert_eq!(water_state.last_reminded_at, None);
        assert_eq!(water_state.updated_at, "2026-01-01T10:00:00Z");
        assert!(history.is_empty());

        Ok(())
    }

    #[test]
    fn collect_due_reminders_at_should_not_reschedule_same_recovery_once_already_triggered(
    ) -> rusqlite::Result<()> {
        let connection = setup_connection()?;
        let repositories = RepositorySet::new();

        connection.execute(
            "UPDATE reminder_state
             SET next_due_at = '2026-01-01T10:01:00Z',
                 last_reminded_at = '2026-01-01T10:01:00Z'
             WHERE type = 'water'",
            [],
        )?;

        let triggered = collect_due_reminders_at_with_idle_observation(
            &connection,
            &repositories,
            &IdleObservation::default(),
            1_767_261_720,
        )?;
        let history = repositories
            .reminder_history()
            .list_recent(&connection, 10, 0)?;

        assert!(triggered.is_empty());
        assert!(history.is_empty());

        Ok(())
    }

    #[test]
    fn collect_due_reminders_at_should_not_repeat_same_due_cycle() -> rusqlite::Result<()> {
        let connection = setup_connection()?;
        let repositories = RepositorySet::new();

        connection.execute(
            "UPDATE reminder_state
             SET last_reminded_at = '2026-01-01T09:45:00Z'
             WHERE type = 'water'",
            [],
        )?;

        let triggered = collect_due_reminders_at_with_idle_observation(
            &connection,
            &repositories,
            &IdleObservation::default(),
            NOW_UNIX_SECONDS,
        )?;
        let history = repositories
            .reminder_history()
            .list_recent(&connection, 10, 0)?;

        assert!(triggered.is_empty());
        assert!(history.is_empty());

        Ok(())
    }

    #[test]
    fn collect_due_reminders_at_should_skip_overdue_rows_while_idle() -> rusqlite::Result<()> {
        let connection = setup_connection()?;
        let repositories = RepositorySet::new();

        let triggered = collect_due_reminders_at_with_idle_observation(
            &connection,
            &repositories,
            &IdleObservation {
                is_idle: true,
                became_active: false,
            },
            NOW_UNIX_SECONDS,
        )?;
        let water_state = repositories
            .reminder_state()
            .get(&connection, ReminderType::Water)?
            .ok_or(rusqlite::Error::QueryReturnedNoRows)?;
        let history = repositories
            .reminder_history()
            .list_recent(&connection, 10, 0)?;

        assert!(triggered.is_empty());
        assert_eq!(
            water_state.next_due_at.as_deref(),
            Some("2026-01-01T09:45:00Z")
        );
        assert_eq!(water_state.last_reminded_at, None);
        assert!(history.is_empty());

        Ok(())
    }

    #[test]
    fn collect_due_reminders_at_should_schedule_recovery_when_user_becomes_active(
    ) -> rusqlite::Result<()> {
        let connection = setup_connection()?;
        let repositories = RepositorySet::new();

        let triggered = collect_due_reminders_at_with_idle_observation(
            &connection,
            &repositories,
            &IdleObservation {
                is_idle: false,
                became_active: true,
            },
            NOW_UNIX_SECONDS,
        )?;
        let water_state = repositories
            .reminder_state()
            .get(&connection, ReminderType::Water)?
            .ok_or(rusqlite::Error::QueryReturnedNoRows)?;
        let history = repositories
            .reminder_history()
            .list_recent(&connection, 10, 0)?;
        let expected_recovery_due_at = current_timestamp(&connection, NOW_UNIX_SECONDS + 60)?;

        assert!(triggered.is_empty());
        assert_eq!(
            water_state.next_due_at.as_deref(),
            Some(expected_recovery_due_at.as_str())
        );
        assert_eq!(water_state.last_reminded_at, None);
        assert_eq!(water_state.updated_at, "2026-01-01T10:00:00Z");
        assert!(history.is_empty());

        Ok(())
    }

    #[test]
    fn collect_due_reminders_at_should_not_reschedule_idle_recovery_after_due_time_moves_forward(
    ) -> rusqlite::Result<()> {
        let connection = setup_connection()?;
        let repositories = RepositorySet::new();

        connection.execute(
            "UPDATE reminder_state
             SET next_due_at = '2026-01-01T10:01:00Z'
             WHERE type = 'water'",
            [],
        )?;

        let triggered = collect_due_reminders_at_with_idle_observation(
            &connection,
            &repositories,
            &IdleObservation {
                is_idle: false,
                became_active: true,
            },
            NOW_UNIX_SECONDS,
        )?;
        let water_state = repositories
            .reminder_state()
            .get(&connection, ReminderType::Water)?
            .ok_or(rusqlite::Error::QueryReturnedNoRows)?;
        let history = repositories
            .reminder_history()
            .list_recent(&connection, 10, 0)?;

        assert!(triggered.is_empty());
        assert_eq!(
            water_state.next_due_at.as_deref(),
            Some("2026-01-01T10:01:00Z")
        );
        assert!(history.is_empty());

        Ok(())
    }

    #[test]
    fn collect_due_reminders_at_should_trigger_recovery_due_once() -> rusqlite::Result<()> {
        let connection = setup_connection()?;
        let repositories = RepositorySet::new();

        connection.execute(
            "UPDATE reminder_state
             SET next_due_at = '2026-01-01T10:01:00Z'
             WHERE type = 'water'",
            [],
        )?;

        let triggered = collect_due_reminders_at_with_idle_observation(
            &connection,
            &repositories,
            &IdleObservation::default(),
            1_767_261_660,
        )?;
        let water_state = repositories
            .reminder_state()
            .get(&connection, ReminderType::Water)?
            .ok_or(rusqlite::Error::QueryReturnedNoRows)?;
        let history = repositories
            .reminder_history()
            .list_recent(&connection, 10, 0)?;

        assert_eq!(triggered, vec![ReminderType::Water]);
        assert_eq!(
            water_state.last_reminded_at.as_deref(),
            Some("2026-01-01T10:01:00Z")
        );
        assert_eq!(history.len(), 1);
        assert_eq!(history[0].triggered_at, "2026-01-01T10:01:00Z");

        Ok(())
    }

    #[test]
    fn collect_due_reminders_at_should_expire_previous_shown_before_inserting_new_history(
    ) -> rusqlite::Result<()> {
        let connection = setup_connection()?;
        let repositories = RepositorySet::new();

        repositories.reminder_history().insert_shown(
            &connection,
            ReminderType::Water,
            "2026-01-01T09:45:00Z",
        )?;
        connection.execute(
            "UPDATE reminder_state
             SET next_due_at = '2026-01-01T10:01:00Z'
             WHERE type = 'water'",
            [],
        )?;

        let triggered = collect_due_reminders_at_with_idle_observation(
            &connection,
            &repositories,
            &IdleObservation::default(),
            1_767_261_660,
        )?;
        let history = repositories
            .reminder_history()
            .list_recent(&connection, 10, 0)?;

        assert_eq!(triggered, vec![ReminderType::Water]);
        assert_eq!(history.len(), 2);
        assert_eq!(history[0].triggered_at, "2026-01-01T10:01:00Z");
        assert_eq!(history[0].status, ReminderHistoryStatus::Shown);
        assert_eq!(history[0].action_taken, None);
        assert_eq!(history[0].action_taken_at, None);
        assert_eq!(history[1].triggered_at, "2026-01-01T09:45:00Z");
        assert_eq!(history[1].status, ReminderHistoryStatus::Expired);
        assert_eq!(
            history[1].action_taken,
            Some(crate::domain::ReminderHistoryAction::Ignored)
        );
        assert_eq!(
            history[1].action_taken_at.as_deref(),
            Some("2026-01-01T10:01:00Z")
        );

        Ok(())
    }

    #[test]
    fn collect_due_reminders_at_should_keep_pause_priority_over_idle_recovery(
    ) -> rusqlite::Result<()> {
        let connection = setup_connection()?;
        let repositories = RepositorySet::new();

        connection.execute(
            "UPDATE reminder_state
             SET is_paused = 1,
                 paused_until = '2026-01-01T10:30:00Z'
             WHERE type = 'water'",
            [],
        )?;

        let triggered = collect_due_reminders_at_with_idle_observation(
            &connection,
            &repositories,
            &IdleObservation {
                is_idle: false,
                became_active: true,
            },
            NOW_UNIX_SECONDS,
        )?;
        let water_state = repositories
            .reminder_state()
            .get(&connection, ReminderType::Water)?
            .ok_or(rusqlite::Error::QueryReturnedNoRows)?;

        assert!(triggered.is_empty());
        assert_eq!(
            water_state.next_due_at.as_deref(),
            Some("2026-01-01T09:45:00Z")
        );

        Ok(())
    }

    #[test]
    fn collect_due_reminders_at_should_keep_snooze_priority_over_idle_recovery(
    ) -> rusqlite::Result<()> {
        let connection = setup_connection()?;
        let repositories = RepositorySet::new();

        connection.execute(
            "UPDATE reminder_state
             SET snooze_until = '2026-01-01T10:05:00Z',
                 next_due_at = '2026-01-01T09:45:00Z'
             WHERE type = 'water'",
            [],
        )?;

        let triggered = collect_due_reminders_at_with_idle_observation(
            &connection,
            &repositories,
            &IdleObservation {
                is_idle: false,
                became_active: true,
            },
            NOW_UNIX_SECONDS,
        )?;
        let water_state = repositories
            .reminder_state()
            .get(&connection, ReminderType::Water)?
            .ok_or(rusqlite::Error::QueryReturnedNoRows)?;

        assert!(triggered.is_empty());
        assert_eq!(
            water_state.next_due_at.as_deref(),
            Some("2026-01-01T09:45:00Z")
        );

        Ok(())
    }
}

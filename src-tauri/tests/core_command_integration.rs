use std::{
    path::PathBuf,
    sync::{
        atomic::{AtomicU64, Ordering},
        Arc, Mutex,
    },
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use nura_lib::{
    commands::reminder,
    db::DatabaseContext,
    domain::{LogAction, LogSource, ReminderHistoryAction, ReminderHistoryStatus, ReminderType},
    services::ServiceRegistry,
    state::app_state::AppState,
    utils::{Clock, SharedClock},
};

static NEXT_DATABASE_ID: AtomicU64 = AtomicU64::new(1);

const SEEDED_AT_UNIX_SECONDS: u64 = 1_767_258_000;
const ACTION_AT_UNIX_SECONDS: u64 = 1_767_261_600;
const RESUME_AT_UNIX_SECONDS: u64 = 1_767_261_900;

#[derive(Debug, Clone)]
struct TestClock {
    current: Arc<Mutex<SystemTime>>,
}

impl TestClock {
    fn new(now: SystemTime) -> Self {
        Self {
            current: Arc::new(Mutex::new(now)),
        }
    }

    fn current_time(&self) -> SystemTime {
        *self.current.lock().expect("test clock mutex poisoned")
    }

    fn set_unix_seconds(&self, unix_seconds: u64) {
        *self.current.lock().expect("test clock mutex poisoned") =
            unix_seconds_to_system_time(unix_seconds);
    }

    fn shared(&self) -> SharedClock {
        Arc::new(self.clone())
    }
}

impl Clock for TestClock {
    fn now(&self) -> SystemTime {
        self.current_time()
    }
}

struct TestHarness {
    app_state: AppState,
    clock: TestClock,
    database_path: PathBuf,
}

impl TestHarness {
    fn new(test_name: &str) -> Self {
        let clock = TestClock::new(unix_seconds_to_system_time(SEEDED_AT_UNIX_SECONDS));
        let shared_clock = clock.shared();
        let database_path = temp_database_path(test_name);
        let _ = std::fs::remove_file(&database_path);
        let database = DatabaseContext::new(database_path.clone(), clock.current_time())
            .expect("should create test database");
        let app_state = AppState::new(
            shared_clock.clone(),
            database,
            ServiceRegistry::new(shared_clock),
        );
        Self {
            app_state,
            clock,
            database_path,
        }
    }

    fn set_time(&self, unix_seconds: u64) {
        self.clock.set_unix_seconds(unix_seconds);
    }

    fn insert_shown_reminder(&self, reminder_type: ReminderType, triggered_at: &str) -> i64 {
        self.app_state
            .database()
            .with_connection(|connection, repositories| {
                repositories
                    .reminder_history()
                    .insert_shown(connection, reminder_type, triggered_at)
                    .map(|record| record.id)
            })
            .expect("should insert shown reminder history")
    }
}

impl Drop for TestHarness {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.database_path);
    }
}

fn temp_database_path(test_name: &str) -> PathBuf {
    let database_id = NEXT_DATABASE_ID.fetch_add(1, Ordering::Relaxed);
    std::env::temp_dir().join(format!(
        "nura-{test_name}-{}-{database_id}.db",
        std::process::id()
    ))
}

fn unix_seconds_to_system_time(unix_seconds: u64) -> SystemTime {
    UNIX_EPOCH + Duration::from_secs(unix_seconds)
}

#[test]
fn log_water_command_should_update_state_and_backfill_latest_shown_reminder() {
    let harness = TestHarness::new("log-water-command");
    let shown_reminder_id =
        harness.insert_shown_reminder(ReminderType::Water, "2026-01-01T09:55:00Z");
    harness.set_time(ACTION_AT_UNIX_SECONDS);

    let updated =
        reminder::log_completion_action(&harness.app_state, ReminderType::Water, LogSource::Manual)
            .expect("log_water command should succeed");

    let (stored_state, logs, reminders) = harness
        .app_state
        .database()
        .with_connection(|connection, repositories| {
            Ok((
                repositories
                    .reminder_state()
                    .get(connection, ReminderType::Water)?
                    .expect("water state should exist"),
                repositories
                    .activity_logs()
                    .list_recent(connection, 10, 0)?,
                repositories
                    .reminder_history()
                    .list_recent(connection, 10, 0)?,
            ))
        })
        .expect("should inspect persisted water command state");

    assert_eq!(updated.reminder_type, ReminderType::Water);
    assert_eq!(
        updated.last_completed_at.as_deref(),
        Some("2026-01-01T10:00:00Z")
    );
    assert_eq!(
        updated.schedule_anchor_at.as_deref(),
        Some("2026-01-01T10:00:00Z")
    );
    assert_eq!(updated.last_reminded_at, None);
    assert_eq!(updated.next_due_at.as_deref(), Some("2026-01-01T10:45:00Z"));
    assert_eq!(updated.last_snoozed_at, None);
    assert_eq!(updated.snooze_until, None);
    assert_eq!(updated.updated_at, "2026-01-01T10:00:00Z");
    assert_eq!(stored_state, updated);

    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0].reminder_type, ReminderType::Water);
    assert_eq!(logs[0].action, LogAction::Completed);
    assert_eq!(logs[0].source, LogSource::Manual);
    assert_eq!(logs[0].occurred_at, "2026-01-01T10:00:00Z");
    assert_eq!(logs[0].related_reminder_id, Some(shown_reminder_id));

    assert_eq!(reminders.len(), 1);
    assert_eq!(reminders[0].id, shown_reminder_id);
    assert_eq!(reminders[0].status, ReminderHistoryStatus::Acted);
    assert_eq!(
        reminders[0].action_taken,
        Some(ReminderHistoryAction::Completed)
    );
    assert_eq!(
        reminders[0].action_taken_at.as_deref(),
        Some("2026-01-01T10:00:00Z")
    );
}

#[test]
fn log_break_command_should_persist_completion_without_open_reminder_history() {
    let harness = TestHarness::new("log-break-command");
    harness.set_time(ACTION_AT_UNIX_SECONDS);

    let updated =
        reminder::log_completion_action(&harness.app_state, ReminderType::Break, LogSource::Tray)
            .expect("log_break command should succeed");

    let (stored_state, logs, reminders) = harness
        .app_state
        .database()
        .with_connection(|connection, repositories| {
            Ok((
                repositories
                    .reminder_state()
                    .get(connection, ReminderType::Break)?
                    .expect("break state should exist"),
                repositories
                    .activity_logs()
                    .list_recent(connection, 10, 0)?,
                repositories
                    .reminder_history()
                    .list_recent(connection, 10, 0)?,
            ))
        })
        .expect("should inspect persisted break command state");

    assert_eq!(updated.reminder_type, ReminderType::Break);
    assert_eq!(
        updated.last_completed_at.as_deref(),
        Some("2026-01-01T10:00:00Z")
    );
    assert_eq!(
        updated.schedule_anchor_at.as_deref(),
        Some("2026-01-01T10:00:00Z")
    );
    assert_eq!(updated.last_reminded_at, None);
    assert_eq!(updated.next_due_at.as_deref(), Some("2026-01-01T11:00:00Z"));
    assert_eq!(updated.last_snoozed_at, None);
    assert_eq!(updated.snooze_until, None);
    assert_eq!(updated.updated_at, "2026-01-01T10:00:00Z");
    assert_eq!(stored_state, updated);

    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0].reminder_type, ReminderType::Break);
    assert_eq!(logs[0].action, LogAction::Completed);
    assert_eq!(logs[0].source, LogSource::Tray);
    assert_eq!(logs[0].occurred_at, "2026-01-01T10:00:00Z");
    assert_eq!(logs[0].related_reminder_id, None);

    assert!(reminders.is_empty());
}

#[test]
fn snooze_reminder_command_should_update_state_without_changing_last_completed_at() {
    let harness = TestHarness::new("snooze-command");
    let shown_reminder_id =
        harness.insert_shown_reminder(ReminderType::Water, "2026-01-01T09:55:00Z");
    harness.set_time(ACTION_AT_UNIX_SECONDS);

    let updated = reminder::snooze_reminder_action(
        &harness.app_state,
        ReminderType::Water,
        10,
        LogSource::Notification,
    )
    .expect("snooze_reminder command should succeed");

    let (stored_state, logs, reminders) = harness
        .app_state
        .database()
        .with_connection(|connection, repositories| {
            Ok((
                repositories
                    .reminder_state()
                    .get(connection, ReminderType::Water)?
                    .expect("water state should exist"),
                repositories
                    .activity_logs()
                    .list_recent(connection, 10, 0)?,
                repositories
                    .reminder_history()
                    .list_recent(connection, 10, 0)?,
            ))
        })
        .expect("should inspect persisted snooze command state");

    assert_eq!(updated.reminder_type, ReminderType::Water);
    assert_eq!(
        updated.last_completed_at.as_deref(),
        Some("2026-01-01T09:00:00Z")
    );
    assert_eq!(
        updated.schedule_anchor_at.as_deref(),
        Some("2026-01-01T09:00:00Z")
    );
    assert_eq!(updated.last_reminded_at, None);
    assert_eq!(updated.next_due_at.as_deref(), Some("2026-01-01T10:10:00Z"));
    assert_eq!(
        updated.last_snoozed_at.as_deref(),
        Some("2026-01-01T10:00:00Z")
    );
    assert_eq!(
        updated.snooze_until.as_deref(),
        Some("2026-01-01T10:10:00Z")
    );
    assert_eq!(updated.updated_at, "2026-01-01T10:00:00Z");
    assert_eq!(stored_state, updated);

    assert_eq!(logs.len(), 1);
    assert_eq!(logs[0].reminder_type, ReminderType::Water);
    assert_eq!(logs[0].action, LogAction::Snoozed);
    assert_eq!(logs[0].source, LogSource::Notification);
    assert_eq!(logs[0].occurred_at, "2026-01-01T10:00:00Z");
    assert_eq!(logs[0].related_reminder_id, Some(shown_reminder_id));

    assert_eq!(reminders.len(), 1);
    assert_eq!(reminders[0].id, shown_reminder_id);
    assert_eq!(reminders[0].status, ReminderHistoryStatus::Acted);
    assert_eq!(
        reminders[0].action_taken,
        Some(ReminderHistoryAction::Snoozed)
    );
    assert_eq!(
        reminders[0].action_taken_at.as_deref(),
        Some("2026-01-01T10:00:00Z")
    );
}

#[test]
fn pause_all_command_should_pause_both_reminders() {
    let harness = TestHarness::new("pause-all-command");
    harness.set_time(ACTION_AT_UNIX_SECONDS);

    let updated_states = reminder::pause_all_action(&harness.app_state, 30)
        .expect("pause_all command should succeed");

    let stored_states = harness
        .app_state
        .database()
        .with_connection(|connection, repositories| repositories.reminder_state().list(connection))
        .expect("should inspect persisted pause state");

    assert_eq!(updated_states.len(), 2);
    assert_eq!(updated_states, stored_states);
    assert_eq!(updated_states[0].reminder_type, ReminderType::Water);
    assert!(updated_states[0].is_paused);
    assert_eq!(
        updated_states[0].paused_until.as_deref(),
        Some("2026-01-01T10:30:00Z")
    );
    assert_eq!(
        updated_states[0].next_due_at.as_deref(),
        Some("2026-01-01T09:45:00Z")
    );
    assert_eq!(updated_states[0].updated_at, "2026-01-01T10:00:00Z");
    assert_eq!(updated_states[1].reminder_type, ReminderType::Break);
    assert!(updated_states[1].is_paused);
    assert_eq!(
        updated_states[1].paused_until.as_deref(),
        Some("2026-01-01T10:30:00Z")
    );
    assert_eq!(
        updated_states[1].next_due_at.as_deref(),
        Some("2026-01-01T10:00:00Z")
    );
    assert_eq!(updated_states[1].updated_at, "2026-01-01T10:00:00Z");
}

#[test]
fn pause_all_command_should_extend_an_existing_pause_window() {
    let harness = TestHarness::new("pause-all-command-stacked");
    harness.set_time(ACTION_AT_UNIX_SECONDS);

    reminder::pause_all_action(&harness.app_state, 30)
        .expect("initial pause_all command should succeed");
    harness.set_time(ACTION_AT_UNIX_SECONDS + 600);

    let updated_states = reminder::pause_all_action(&harness.app_state, 30)
        .expect("stacked pause_all command should succeed");

    let stored_states = harness
        .app_state
        .database()
        .with_connection(|connection, repositories| repositories.reminder_state().list(connection))
        .expect("should inspect persisted stacked pause state");

    assert_eq!(updated_states.len(), 2);
    assert_eq!(updated_states, stored_states);
    assert_eq!(updated_states[0].reminder_type, ReminderType::Water);
    assert!(updated_states[0].is_paused);
    assert_eq!(
        updated_states[0].paused_until.as_deref(),
        Some("2026-01-01T11:00:00Z")
    );
    assert_eq!(updated_states[0].updated_at, "2026-01-01T10:10:00Z");
    assert_eq!(updated_states[1].reminder_type, ReminderType::Break);
    assert!(updated_states[1].is_paused);
    assert_eq!(
        updated_states[1].paused_until.as_deref(),
        Some("2026-01-01T11:00:00Z")
    );
    assert_eq!(updated_states[1].updated_at, "2026-01-01T10:10:00Z");
}

#[test]
fn resume_all_command_should_clear_pause_and_restore_active_snooze_due_time() {
    let harness = TestHarness::new("resume-all-command");
    harness.set_time(ACTION_AT_UNIX_SECONDS);

    reminder::snooze_reminder_action(
        &harness.app_state,
        ReminderType::Water,
        20,
        LogSource::Notification,
    )
    .expect("snooze_reminder command should succeed before resume test");
    reminder::pause_all_action(&harness.app_state, 30)
        .expect("pause_all command should succeed before resume test");
    harness.set_time(RESUME_AT_UNIX_SECONDS);

    let updated_states =
        reminder::resume_all_action(&harness.app_state).expect("resume_all command should succeed");

    let stored_states = harness
        .app_state
        .database()
        .with_connection(|connection, repositories| repositories.reminder_state().list(connection))
        .expect("should inspect persisted resume state");

    assert_eq!(updated_states.len(), 2);
    assert_eq!(updated_states, stored_states);
    assert_eq!(updated_states[0].reminder_type, ReminderType::Water);
    assert!(!updated_states[0].is_paused);
    assert_eq!(updated_states[0].paused_until, None);
    assert_eq!(
        updated_states[0].snooze_until.as_deref(),
        Some("2026-01-01T10:20:00Z")
    );
    assert_eq!(
        updated_states[0].next_due_at.as_deref(),
        Some("2026-01-01T10:20:00Z")
    );
    assert_eq!(updated_states[0].updated_at, "2026-01-01T10:05:00Z");
    assert_eq!(updated_states[1].reminder_type, ReminderType::Break);
    assert!(!updated_states[1].is_paused);
    assert_eq!(updated_states[1].paused_until, None);
    assert_eq!(
        updated_states[1].next_due_at.as_deref(),
        Some("2026-01-01T10:00:00Z")
    );
    assert_eq!(updated_states[1].updated_at, "2026-01-01T10:05:00Z");
}

#[test]
fn initialize_startup_schedule_session_should_reset_due_times_from_current_time() {
    let harness = TestHarness::new("startup-schedule-session");
    harness.set_time(ACTION_AT_UNIX_SECONDS);

    reminder::snooze_reminder_action(
        &harness.app_state,
        ReminderType::Water,
        20,
        LogSource::Notification,
    )
    .expect("snooze_reminder command should succeed before startup initialization");
    reminder::pause_all_action(&harness.app_state, 30)
        .expect("pause_all command should succeed before startup initialization");
    harness.set_time(RESUME_AT_UNIX_SECONDS);

    let updated_states = reminder::initialize_startup_schedule_session(&harness.app_state)
        .expect("startup schedule session should succeed");

    let stored_states = harness
        .app_state
        .database()
        .with_connection(|connection, repositories| repositories.reminder_state().list(connection))
        .expect("should inspect persisted startup session state");

    assert_eq!(updated_states.len(), 2);
    assert_eq!(updated_states, stored_states);
    assert_eq!(updated_states[0].reminder_type, ReminderType::Water);
    assert_eq!(
        updated_states[0].last_completed_at.as_deref(),
        Some("2026-01-01T09:00:00Z")
    );
    assert_eq!(
        updated_states[0].schedule_anchor_at.as_deref(),
        Some("2026-01-01T10:05:00Z")
    );
    assert_eq!(updated_states[0].last_reminded_at, None);
    assert_eq!(
        updated_states[0].next_due_at.as_deref(),
        Some("2026-01-01T10:50:00Z")
    );
    assert!(!updated_states[0].is_paused);
    assert_eq!(updated_states[0].paused_until, None);
    assert_eq!(updated_states[0].last_snoozed_at, None);
    assert_eq!(updated_states[0].snooze_until, None);
    assert_eq!(updated_states[0].updated_at, "2026-01-01T10:05:00Z");
    assert_eq!(updated_states[1].reminder_type, ReminderType::Break);
    assert_eq!(
        updated_states[1].last_completed_at.as_deref(),
        Some("2026-01-01T09:00:00Z")
    );
    assert_eq!(
        updated_states[1].schedule_anchor_at.as_deref(),
        Some("2026-01-01T10:05:00Z")
    );
    assert_eq!(updated_states[1].last_reminded_at, None);
    assert_eq!(
        updated_states[1].next_due_at.as_deref(),
        Some("2026-01-01T11:05:00Z")
    );
    assert!(!updated_states[1].is_paused);
    assert_eq!(updated_states[1].paused_until, None);
    assert_eq!(updated_states[1].last_snoozed_at, None);
    assert_eq!(updated_states[1].snooze_until, None);
    assert_eq!(updated_states[1].updated_at, "2026-01-01T10:05:00Z");
}

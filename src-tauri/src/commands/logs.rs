use rusqlite::Connection;
use tauri::State;

use crate::db::repositories::RepositorySet;
use crate::domain::{ActivityLogDto, ReminderHistoryDto};
use crate::state::app_state::AppState;

const DEFAULT_PAGE_SIZE: i64 = 50;
const MAX_PAGE_SIZE: i64 = 200;

#[tauri::command]
pub fn get_recent_logs(
    state: State<'_, AppState>,
    limit: i64,
    offset: i64,
) -> Result<Vec<ActivityLogDto>, String> {
    let (limit, offset) = sanitize_pagination(limit, offset);

    state
        .database()
        .with_connection(|connection, repositories| {
            load_recent_logs(connection, repositories, limit, offset)
        })
        .map_err(|error| error.to_string())
}

#[tauri::command]
pub fn get_recent_reminders(
    state: State<'_, AppState>,
    limit: i64,
    offset: i64,
) -> Result<Vec<ReminderHistoryDto>, String> {
    let (limit, offset) = sanitize_pagination(limit, offset);

    state
        .database()
        .with_connection(|connection, repositories| {
            load_recent_reminders(connection, repositories, limit, offset)
        })
        .map_err(|error| error.to_string())
}

fn load_recent_logs(
    connection: &Connection,
    repositories: &RepositorySet,
    limit: i64,
    offset: i64,
) -> rusqlite::Result<Vec<ActivityLogDto>> {
    repositories
        .activity_logs()
        .list_recent(connection, limit, offset)
        .map(|records| records.into_iter().map(Into::into).collect())
}

fn load_recent_reminders(
    connection: &Connection,
    repositories: &RepositorySet,
    limit: i64,
    offset: i64,
) -> rusqlite::Result<Vec<ReminderHistoryDto>> {
    repositories
        .reminder_history()
        .list_recent(connection, limit, offset)
        .map(|records| records.into_iter().map(Into::into).collect())
}

fn sanitize_pagination(limit: i64, offset: i64) -> (i64, i64) {
    let limit = if limit <= 0 {
        DEFAULT_PAGE_SIZE
    } else {
        limit.min(MAX_PAGE_SIZE)
    };

    (limit, offset.max(0))
}

#[cfg(test)]
mod tests {
    use rusqlite::{params, Connection};

    use super::{load_recent_logs, load_recent_reminders, sanitize_pagination};
    use crate::db::{migrations::MigrationRunner, repositories::RepositorySet};
    use crate::domain::{LogAction, LogSource, ReminderType};

    fn setup_connection() -> rusqlite::Result<Connection> {
        let mut connection = Connection::open_in_memory()?;
        MigrationRunner::new().run(&mut connection)?;

        Ok(connection)
    }

    #[test]
    fn get_recent_logs_should_return_reverse_chronological_page() -> rusqlite::Result<()> {
        let connection = setup_connection()?;
        let repositories = RepositorySet::new();

        repositories.activity_logs().insert(
            &connection,
            crate::db::repositories::NewActivityLog {
                reminder_type: ReminderType::Water,
                action: LogAction::Completed,
                source: LogSource::Manual,
                occurred_at: "2026-01-01T09:00:00Z",
                related_reminder_id: None,
                note: Some("first"),
            },
        )?;
        repositories.activity_logs().insert(
            &connection,
            crate::db::repositories::NewActivityLog {
                reminder_type: ReminderType::Break,
                action: LogAction::Snoozed,
                source: LogSource::Tray,
                occurred_at: "2026-01-01T09:05:00Z",
                related_reminder_id: None,
                note: Some("second"),
            },
        )?;
        repositories.activity_logs().insert(
            &connection,
            crate::db::repositories::NewActivityLog {
                reminder_type: ReminderType::Water,
                action: LogAction::Skipped,
                source: LogSource::Notification,
                occurred_at: "2026-01-01T09:10:00Z",
                related_reminder_id: None,
                note: Some("third"),
            },
        )?;

        let logs = load_recent_logs(&connection, &repositories, 2, 1)?;

        assert_eq!(logs.len(), 2);
        assert_eq!(logs[0].occurred_at, "2026-01-01T09:05:00Z");
        assert_eq!(logs[0].note.as_deref(), Some("second"));
        assert_eq!(logs[1].occurred_at, "2026-01-01T09:00:00Z");
        assert_eq!(logs[1].note.as_deref(), Some("first"));

        Ok(())
    }

    #[test]
    fn get_recent_reminders_should_return_reverse_chronological_page() -> rusqlite::Result<()> {
        let connection = setup_connection()?;
        let repositories = RepositorySet::new();

        connection.execute(
            "INSERT INTO reminder_history (type, triggered_at, status, action_taken, action_taken_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                ReminderType::Water.as_str(),
                "2026-01-01T09:00:00Z",
                crate::domain::ReminderHistoryStatus::Shown.as_str(),
                Option::<&str>::None,
                Option::<&str>::None,
            ],
        )?;
        connection.execute(
            "INSERT INTO reminder_history (type, triggered_at, status, action_taken, action_taken_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                ReminderType::Break.as_str(),
                "2026-01-01T09:05:00Z",
                crate::domain::ReminderHistoryStatus::Acted.as_str(),
                Some(crate::domain::ReminderHistoryAction::Completed.as_str()),
                Some("2026-01-01T09:06:00Z"),
            ],
        )?;
        connection.execute(
            "INSERT INTO reminder_history (type, triggered_at, status, action_taken, action_taken_at)
             VALUES (?1, ?2, ?3, ?4, ?5)",
            params![
                ReminderType::Water.as_str(),
                "2026-01-01T09:10:00Z",
                crate::domain::ReminderHistoryStatus::Expired.as_str(),
                Some(crate::domain::ReminderHistoryAction::Ignored.as_str()),
                Some("2026-01-01T09:15:00Z"),
            ],
        )?;

        let reminders = load_recent_reminders(&connection, &repositories, 2, 1)?;

        assert_eq!(reminders.len(), 2);
        assert_eq!(reminders[0].triggered_at, "2026-01-01T09:05:00Z");
        assert_eq!(reminders[1].triggered_at, "2026-01-01T09:00:00Z");
        assert_eq!(
            reminders[0].status,
            crate::domain::ReminderHistoryStatus::Acted
        );
        assert_eq!(
            reminders[1].status,
            crate::domain::ReminderHistoryStatus::Shown
        );

        Ok(())
    }

    #[test]
    fn sanitize_pagination_should_clamp_invalid_values() {
        assert_eq!(sanitize_pagination(0, -5), (50, 0));
        assert_eq!(sanitize_pagination(-10, 3), (50, 3));
        assert_eq!(sanitize_pagination(999, -1), (200, 0));
        assert_eq!(sanitize_pagination(25, 4), (25, 4));
    }
}

//! Database access scaffolding for the reminder application.

pub mod migrations;
pub mod repositories;

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{SystemTime, UNIX_EPOCH};

use migrations::MigrationRunner;
use repositories::RepositorySet;
use rusqlite::{params, Connection, Transaction};

const SETTINGS_ROW_ID: i64 = 1;
const DEFAULT_WATER_INTERVAL_MINUTES: i64 = 45;
const DEFAULT_BREAK_INTERVAL_MINUTES: i64 = 60;
const DEFAULT_QUIET_START_TIME: &str = "22:30";
const DEFAULT_QUIET_END_TIME: &str = "08:00";
const DEFAULT_IDLE_THRESHOLD_MINUTES: i64 = 10;
const DEFAULT_REMINDER_SOUND_ENABLED: i64 = 1;

#[derive(Debug, Clone)]
pub struct DatabaseContext {
    database_path: Arc<PathBuf>,
    migrations: Arc<MigrationRunner>,
    repositories: Arc<RepositorySet>,
}

impl DatabaseContext {
    pub fn new(
        database_path: impl Into<PathBuf>,
        initialized_at: SystemTime,
    ) -> rusqlite::Result<Self> {
        let database_path = database_path.into();
        let migrations = Arc::new(MigrationRunner::new());
        let mut connection = Connection::open(&database_path)?;

        configure_connection(&connection)?;
        migrations.run(&mut connection)?;
        seed_defaults(&mut connection, initialized_at)?;

        Ok(Self {
            database_path: Arc::new(database_path),
            migrations,
            repositories: Arc::new(RepositorySet::new()),
        })
    }

    pub fn path(&self) -> &Path {
        self.database_path.as_path()
    }

    pub fn path_buf(&self) -> PathBuf {
        self.database_path.as_ref().clone()
    }

    pub fn migrations(&self) -> Arc<MigrationRunner> {
        Arc::clone(&self.migrations)
    }

    pub fn repositories(&self) -> Arc<RepositorySet> {
        Arc::clone(&self.repositories)
    }

    pub fn with_connection<T, F>(&self, operation: F) -> rusqlite::Result<T>
    where
        F: FnOnce(&Connection, &RepositorySet) -> rusqlite::Result<T>,
    {
        let connection = self.open_connection()?;

        operation(&connection, self.repositories.as_ref())
    }

    pub fn with_transaction<T, F>(&self, operation: F) -> rusqlite::Result<T>
    where
        F: FnOnce(&Transaction<'_>, &RepositorySet) -> rusqlite::Result<T>,
    {
        let mut connection = self.open_connection()?;
        let transaction = connection.transaction()?;
        let result = operation(&transaction, self.repositories.as_ref())?;

        transaction.commit()?;

        Ok(result)
    }

    fn open_connection(&self) -> rusqlite::Result<Connection> {
        let connection = Connection::open(self.path())?;
        configure_connection(&connection)?;

        Ok(connection)
    }
}

fn configure_connection(connection: &Connection) -> rusqlite::Result<()> {
    connection.pragma_update(None, "foreign_keys", true)
}

fn seed_defaults(connection: &mut Connection, initialized_at: SystemTime) -> rusqlite::Result<()> {
    let initialized_at_unix_seconds = system_time_to_unix_seconds(initialized_at)?;
    let transaction = connection.transaction()?;

    transaction.execute(
        "INSERT OR IGNORE INTO settings (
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
            ?1,
            ?2,
            ?3,
            1,
            1,
            1,
            ?4,
            ?5,
            1,
            ?6,
            1,
            ?7,
            strftime('%Y-%m-%dT%H:%M:%SZ', ?8, 'unixepoch'),
            strftime('%Y-%m-%dT%H:%M:%SZ', ?8, 'unixepoch')
        )",
        params![
            SETTINGS_ROW_ID,
            DEFAULT_WATER_INTERVAL_MINUTES,
            DEFAULT_BREAK_INTERVAL_MINUTES,
            DEFAULT_QUIET_START_TIME,
            DEFAULT_QUIET_END_TIME,
            DEFAULT_IDLE_THRESHOLD_MINUTES,
            DEFAULT_REMINDER_SOUND_ENABLED,
            initialized_at_unix_seconds,
        ],
    )?;

    let (water_interval_minutes, break_interval_minutes) = load_settings_intervals(&transaction)?;

    seed_reminder_state(
        &transaction,
        "water",
        water_interval_minutes,
        initialized_at_unix_seconds,
    )?;
    seed_reminder_state(
        &transaction,
        "break",
        break_interval_minutes,
        initialized_at_unix_seconds,
    )?;

    transaction.commit()
}

fn load_settings_intervals(transaction: &Transaction<'_>) -> rusqlite::Result<(i64, i64)> {
    transaction.query_row(
        "SELECT water_interval_minutes, break_interval_minutes FROM settings WHERE id = ?1",
        [SETTINGS_ROW_ID],
        |row| Ok((row.get(0)?, row.get(1)?)),
    )
}

fn seed_reminder_state(
    transaction: &Transaction<'_>,
    reminder_type: &str,
    interval_minutes: i64,
    initialized_at_unix_seconds: i64,
) -> rusqlite::Result<()> {
    let next_due_at_unix_seconds =
        due_at_unix_seconds(initialized_at_unix_seconds, interval_minutes)?;

    transaction.execute(
        "INSERT OR IGNORE INTO reminder_state (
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
        ) VALUES (
            ?1,
            strftime('%Y-%m-%dT%H:%M:%SZ', ?2, 'unixepoch'),
            strftime('%Y-%m-%dT%H:%M:%SZ', ?2, 'unixepoch'),
            NULL,
            strftime('%Y-%m-%dT%H:%M:%SZ', ?3, 'unixepoch'),
            0,
            NULL,
            NULL,
            NULL,
            strftime('%Y-%m-%dT%H:%M:%SZ', ?2, 'unixepoch')
        )",
        params![
            reminder_type,
            initialized_at_unix_seconds,
            next_due_at_unix_seconds
        ],
    )?;

    Ok(())
}

fn system_time_to_unix_seconds(timestamp: SystemTime) -> rusqlite::Result<i64> {
    let duration_since_epoch = timestamp
        .duration_since(UNIX_EPOCH)
        .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))?;

    i64::try_from(duration_since_epoch.as_secs())
        .map_err(|error| rusqlite::Error::ToSqlConversionFailure(Box::new(error)))
}

fn due_at_unix_seconds(
    initialized_at_unix_seconds: i64,
    interval_minutes: i64,
) -> rusqlite::Result<i64> {
    let interval_seconds = interval_minutes.checked_mul(60).ok_or_else(|| {
        rusqlite::Error::ToSqlConversionFailure(Box::new(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            format!("invalid interval minutes: {interval_minutes}"),
        )))
    })?;

    initialized_at_unix_seconds
        .checked_add(interval_seconds)
        .ok_or_else(|| {
            rusqlite::Error::ToSqlConversionFailure(Box::new(std::io::Error::new(
                std::io::ErrorKind::InvalidInput,
                format!(
                "invalid next due timestamp for {initialized_at_unix_seconds} + {interval_seconds}"
            ),
            )))
        })
}

#[cfg(test)]
mod tests {
    use std::time::{Duration, UNIX_EPOCH};

    use rusqlite::Connection;

    use super::{migrations::MigrationRunner, seed_defaults};

    mod seed_defaults_tests {
        use super::*;

        #[test]
        fn should_insert_settings_and_reminder_rows_when_database_is_empty() -> rusqlite::Result<()>
        {
            let mut connection = Connection::open_in_memory()?;
            MigrationRunner::new().run(&mut connection)?;

            seed_defaults(&mut connection, UNIX_EPOCH)?;

            let settings_count: i64 =
                connection.query_row("SELECT COUNT(*) FROM settings", [], |row| row.get(0))?;
            assert_eq!(settings_count, 1);

            let settings = connection.query_row(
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
                |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, i64>(2)?,
                        row.get::<_, i64>(3)?,
                        row.get::<_, i64>(4)?,
                        row.get::<_, String>(5)?,
                        row.get::<_, String>(6)?,
                        row.get::<_, i64>(7)?,
                        row.get::<_, i64>(8)?,
                        row.get::<_, i64>(9)?,
                        row.get::<_, i64>(10)?,
                        row.get::<_, String>(11)?,
                        row.get::<_, String>(12)?,
                    ))
                },
            )?;
            assert_eq!(settings.0, 45);
            assert_eq!(settings.1, 60);
            assert_eq!(settings.2, 1);
            assert_eq!(settings.3, 1);
            assert_eq!(settings.4, 1);
            assert_eq!(settings.5, "22:30");
            assert_eq!(settings.6, "08:00");
            assert_eq!(settings.7, 1);
            assert_eq!(settings.8, 10);
            assert_eq!(settings.9, 1);
            assert_eq!(settings.10, 1);
            assert_eq!(settings.11, "1970-01-01T00:00:00Z");
            assert_eq!(settings.12, "1970-01-01T00:00:00Z");

            let reminder_state_count: i64 =
                connection
                    .query_row("SELECT COUNT(*) FROM reminder_state", [], |row| row.get(0))?;
            assert_eq!(reminder_state_count, 2);

            let water_state = connection.query_row(
                "SELECT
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
                 WHERE type = 'water'",
                [],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, Option<String>>(2)?,
                        row.get::<_, String>(3)?,
                        row.get::<_, i64>(4)?,
                        row.get::<_, Option<String>>(5)?,
                        row.get::<_, Option<String>>(6)?,
                        row.get::<_, Option<String>>(7)?,
                        row.get::<_, String>(8)?,
                    ))
                },
            )?;
            assert_eq!(
                water_state,
                (
                    "1970-01-01T00:00:00Z".to_string(),
                    "1970-01-01T00:00:00Z".to_string(),
                    None,
                    "1970-01-01T00:45:00Z".to_string(),
                    0,
                    None,
                    None,
                    None,
                    "1970-01-01T00:00:00Z".to_string(),
                )
            );

            let break_state = connection.query_row(
                "SELECT
                    last_completed_at,
                    schedule_anchor_at,
                    next_due_at,
                    updated_at
                 FROM reminder_state
                 WHERE type = 'break'",
                [],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                    ))
                },
            )?;
            assert_eq!(
                break_state,
                (
                    "1970-01-01T00:00:00Z".to_string(),
                    "1970-01-01T00:00:00Z".to_string(),
                    "1970-01-01T01:00:00Z".to_string(),
                    "1970-01-01T00:00:00Z".to_string(),
                )
            );

            Ok(())
        }

        #[test]
        fn should_preserve_existing_rows_and_fill_missing_state_from_settings_intervals(
        ) -> rusqlite::Result<()> {
            let mut connection = Connection::open_in_memory()?;
            MigrationRunner::new().run(&mut connection)?;
            seed_defaults(&mut connection, UNIX_EPOCH)?;

            connection.execute(
                "UPDATE settings
                 SET water_interval_minutes = 30,
                     break_interval_minutes = 90,
                     water_enabled = 0,
                     updated_at = '1999-01-01T00:00:00Z'
                 WHERE id = 1",
                [],
            )?;
            connection.execute(
                "UPDATE reminder_state
                 SET last_completed_at = '1999-01-01T00:00:00Z',
                     schedule_anchor_at = '1999-01-01T00:00:00Z',
                     next_due_at = '1999-01-01T00:30:00Z',
                     updated_at = '1999-01-01T00:00:00Z'
                 WHERE type = 'water'",
                [],
            )?;
            connection.execute("DELETE FROM reminder_state WHERE type = 'break'", [])?;

            let later = UNIX_EPOCH + Duration::from_secs(3_600);
            seed_defaults(&mut connection, later)?;

            let settings = connection.query_row(
                "SELECT
                    water_interval_minutes,
                    break_interval_minutes,
                    water_enabled,
                    reminder_sound_enabled,
                    updated_at
                 FROM settings
                 WHERE id = 1",
                [],
                |row| {
                    Ok((
                        row.get::<_, i64>(0)?,
                        row.get::<_, i64>(1)?,
                        row.get::<_, i64>(2)?,
                        row.get::<_, i64>(3)?,
                        row.get::<_, String>(4)?,
                    ))
                },
            )?;
            assert_eq!(settings, (30, 90, 0, 1, "1999-01-01T00:00:00Z".to_string()));

            let water_state = connection.query_row(
                "SELECT last_completed_at, schedule_anchor_at, next_due_at, updated_at
                 FROM reminder_state
                 WHERE type = 'water'",
                [],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                    ))
                },
            )?;
            assert_eq!(
                water_state,
                (
                    "1999-01-01T00:00:00Z".to_string(),
                    "1999-01-01T00:00:00Z".to_string(),
                    "1999-01-01T00:30:00Z".to_string(),
                    "1999-01-01T00:00:00Z".to_string(),
                )
            );

            let break_state = connection.query_row(
                "SELECT last_completed_at, schedule_anchor_at, next_due_at, updated_at
                 FROM reminder_state
                 WHERE type = 'break'",
                [],
                |row| {
                    Ok((
                        row.get::<_, String>(0)?,
                        row.get::<_, String>(1)?,
                        row.get::<_, String>(2)?,
                        row.get::<_, String>(3)?,
                    ))
                },
            )?;
            assert_eq!(
                break_state,
                (
                    "1970-01-01T01:00:00Z".to_string(),
                    "1970-01-01T01:00:00Z".to_string(),
                    "1970-01-01T02:30:00Z".to_string(),
                    "1970-01-01T01:00:00Z".to_string(),
                )
            );

            Ok(())
        }
    }
}

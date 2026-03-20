use rusqlite::Connection;

const CURRENT_SCHEMA_VERSION: i64 = 3;
const REMINDER_SOUND_SETTING_SCHEMA_VERSION: i64 = 2;
const INITIAL_SCHEMA_SQL: &str = r#"
CREATE TABLE IF NOT EXISTS settings (
    id INTEGER PRIMARY KEY CHECK (id = 1),
    water_interval_minutes INTEGER NOT NULL,
    break_interval_minutes INTEGER NOT NULL,
    water_enabled INTEGER NOT NULL CHECK (water_enabled IN (0, 1)),
    break_enabled INTEGER NOT NULL CHECK (break_enabled IN (0, 1)),
    quiet_hours_enabled INTEGER NOT NULL CHECK (quiet_hours_enabled IN (0, 1)),
    quiet_start_time TEXT,
    quiet_end_time TEXT,
    idle_pause_enabled INTEGER NOT NULL CHECK (idle_pause_enabled IN (0, 1)),
    idle_threshold_minutes INTEGER NOT NULL,
    auto_start_enabled INTEGER NOT NULL CHECK (auto_start_enabled IN (0, 1)),
    reminder_sound_enabled INTEGER NOT NULL CHECK (reminder_sound_enabled IN (0, 1)),
    created_at TEXT NOT NULL,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS reminder_state (
    type TEXT PRIMARY KEY CHECK (type IN ('water', 'break')),
    last_completed_at TEXT,
    schedule_anchor_at TEXT,
    last_reminded_at TEXT,
    next_due_at TEXT,
    is_paused INTEGER NOT NULL CHECK (is_paused IN (0, 1)),
    paused_until TEXT,
    last_snoozed_at TEXT,
    snooze_until TEXT,
    updated_at TEXT NOT NULL
);

CREATE TABLE IF NOT EXISTS reminder_history (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    type TEXT NOT NULL CHECK (type IN ('water', 'break')),
    triggered_at TEXT NOT NULL,
    status TEXT NOT NULL CHECK (status IN ('shown', 'acted', 'expired')),
    action_taken TEXT CHECK (action_taken IN ('completed', 'snoozed', 'ignored')),
    action_taken_at TEXT
);

CREATE TABLE IF NOT EXISTS activity_logs (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    type TEXT NOT NULL CHECK (type IN ('water', 'break')),
    action TEXT NOT NULL CHECK (action IN ('completed', 'snoozed', 'skipped', 'auto_reset')),
    source TEXT NOT NULL CHECK (source IN ('manual', 'tray', 'notification', 'system', 'reminder_window')),
    occurred_at TEXT NOT NULL,
    related_reminder_id INTEGER,
    note TEXT,
    FOREIGN KEY (related_reminder_id) REFERENCES reminder_history(id) ON DELETE SET NULL
);

CREATE INDEX IF NOT EXISTS idx_activity_logs_occurred_at
    ON activity_logs (occurred_at DESC);
CREATE INDEX IF NOT EXISTS idx_activity_logs_related_reminder_id
    ON activity_logs (related_reminder_id);
CREATE INDEX IF NOT EXISTS idx_reminder_history_type_triggered_at
    ON reminder_history (type, triggered_at DESC);
"#;
const ADD_REMINDER_SOUND_SETTING_SQL: &str = r#"
ALTER TABLE settings
    ADD COLUMN reminder_sound_enabled INTEGER NOT NULL DEFAULT 1 CHECK (reminder_sound_enabled IN (0, 1));
"#;
const ADD_SCHEDULE_ANCHOR_SQL: &str = r#"
ALTER TABLE reminder_state
    ADD COLUMN schedule_anchor_at TEXT;

UPDATE reminder_state
    SET schedule_anchor_at = last_completed_at
    WHERE schedule_anchor_at IS NULL;
"#;

#[derive(Debug, Default)]
pub struct MigrationRunner;

impl MigrationRunner {
    pub fn new() -> Self {
        Self
    }

    pub fn run(&self, connection: &mut Connection) -> rusqlite::Result<()> {
        let current_version = self.current_version(connection)?;

        match current_version {
            0 => self.apply_initial_schema(connection)?,
            1 => {
                self.apply_reminder_sound_setting_migration(connection)?;
                self.apply_schedule_anchor_migration(connection)?;
            }
            2 => self.apply_schedule_anchor_migration(connection)?,
            _ => {}
        }

        Ok(())
    }

    fn current_version(&self, connection: &Connection) -> rusqlite::Result<i64> {
        connection.pragma_query_value(None, "user_version", |row| row.get(0))
    }

    fn apply_initial_schema(&self, connection: &mut Connection) -> rusqlite::Result<()> {
        let transaction = connection.transaction()?;
        transaction.execute_batch(INITIAL_SCHEMA_SQL)?;
        transaction.pragma_update(None, "user_version", CURRENT_SCHEMA_VERSION)?;
        transaction.commit()
    }

    fn apply_reminder_sound_setting_migration(
        &self,
        connection: &mut Connection,
    ) -> rusqlite::Result<()> {
        let transaction = connection.transaction()?;
        transaction.execute_batch(ADD_REMINDER_SOUND_SETTING_SQL)?;
        transaction.pragma_update(None, "user_version", REMINDER_SOUND_SETTING_SCHEMA_VERSION)?;
        transaction.commit()
    }

    fn apply_schedule_anchor_migration(&self, connection: &mut Connection) -> rusqlite::Result<()> {
        let transaction = connection.transaction()?;
        transaction.execute_batch(ADD_SCHEDULE_ANCHOR_SQL)?;
        transaction.pragma_update(None, "user_version", CURRENT_SCHEMA_VERSION)?;
        transaction.commit()
    }
}

#[cfg(test)]
mod tests {
    use rusqlite::Connection;

    use super::{MigrationRunner, CURRENT_SCHEMA_VERSION};

    #[test]
    fn run_should_create_latest_schema_for_new_database() -> rusqlite::Result<()> {
        let mut connection = Connection::open_in_memory()?;

        MigrationRunner::new().run(&mut connection)?;

        let version: i64 = connection.pragma_query_value(None, "user_version", |row| row.get(0))?;
        let column_count: i64 = connection.query_row(
            "SELECT COUNT(*)
             FROM pragma_table_info('settings')
             WHERE name = 'reminder_sound_enabled'",
            [],
            |row| row.get(0),
        )?;
        let schedule_anchor_column_count: i64 = connection.query_row(
            "SELECT COUNT(*)
             FROM pragma_table_info('reminder_state')
             WHERE name = 'schedule_anchor_at'",
            [],
            |row| row.get(0),
        )?;

        assert_eq!(version, CURRENT_SCHEMA_VERSION);
        assert_eq!(column_count, 1);
        assert_eq!(schedule_anchor_column_count, 1);

        Ok(())
    }

    #[test]
    fn run_should_migrate_version_one_settings_and_reminder_state_tables() -> rusqlite::Result<()> {
        let mut connection = Connection::open_in_memory()?;
        connection.execute_batch(
            "CREATE TABLE settings (
                id INTEGER PRIMARY KEY CHECK (id = 1),
                water_interval_minutes INTEGER NOT NULL,
                break_interval_minutes INTEGER NOT NULL,
                water_enabled INTEGER NOT NULL CHECK (water_enabled IN (0, 1)),
                break_enabled INTEGER NOT NULL CHECK (break_enabled IN (0, 1)),
                quiet_hours_enabled INTEGER NOT NULL CHECK (quiet_hours_enabled IN (0, 1)),
                quiet_start_time TEXT,
                quiet_end_time TEXT,
                idle_pause_enabled INTEGER NOT NULL CHECK (idle_pause_enabled IN (0, 1)),
                idle_threshold_minutes INTEGER NOT NULL,
                auto_start_enabled INTEGER NOT NULL CHECK (auto_start_enabled IN (0, 1)),
                created_at TEXT NOT NULL,
                updated_at TEXT NOT NULL
            );
            CREATE TABLE reminder_state (
                type TEXT PRIMARY KEY CHECK (type IN ('water', 'break')),
                last_completed_at TEXT,
                last_reminded_at TEXT,
                next_due_at TEXT,
                is_paused INTEGER NOT NULL CHECK (is_paused IN (0, 1)),
                paused_until TEXT,
                last_snoozed_at TEXT,
                snooze_until TEXT,
                updated_at TEXT NOT NULL
            );
            PRAGMA user_version = 1;
            INSERT INTO settings (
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
                created_at,
                updated_at
            ) VALUES (
                1,
                45,
                60,
                1,
                1,
                0,
                '22:30',
                '08:00',
                1,
                10,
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
            ) VALUES (
                'water',
                '2026-01-01T09:00:00Z',
                NULL,
                '2026-01-01T09:45:00Z',
                0,
                NULL,
                NULL,
                NULL,
                '2026-01-01T09:00:00Z'
            );",
        )?;

        MigrationRunner::new().run(&mut connection)?;

        let reminder_sound_enabled: i64 = connection.query_row(
            "SELECT reminder_sound_enabled FROM settings WHERE id = 1",
            [],
            |row| row.get(0),
        )?;
        let schedule_anchor_at: Option<String> = connection.query_row(
            "SELECT schedule_anchor_at FROM reminder_state WHERE type = 'water'",
            [],
            |row| row.get(0),
        )?;
        let user_version: i64 =
            connection.pragma_query_value(None, "user_version", |row| row.get(0))?;

        assert_eq!(reminder_sound_enabled, 1);
        assert_eq!(schedule_anchor_at.as_deref(), Some("2026-01-01T09:00:00Z"));
        assert_eq!(user_version, CURRENT_SCHEMA_VERSION);

        Ok(())
    }

    #[test]
    fn run_should_migrate_version_two_reminder_state_table() -> rusqlite::Result<()> {
        let mut connection = Connection::open_in_memory()?;
        connection.execute_batch(
            "CREATE TABLE reminder_state (
                type TEXT PRIMARY KEY CHECK (type IN ('water', 'break')),
                last_completed_at TEXT,
                last_reminded_at TEXT,
                next_due_at TEXT,
                is_paused INTEGER NOT NULL CHECK (is_paused IN (0, 1)),
                paused_until TEXT,
                last_snoozed_at TEXT,
                snooze_until TEXT,
                updated_at TEXT NOT NULL
            );
            PRAGMA user_version = 2;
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
            ) VALUES (
                'break',
                '2026-01-01T09:00:00Z',
                NULL,
                '2026-01-01T10:00:00Z',
                0,
                NULL,
                NULL,
                NULL,
                '2026-01-01T09:00:00Z'
            );",
        )?;

        MigrationRunner::new().run(&mut connection)?;

        let schedule_anchor_at: Option<String> = connection.query_row(
            "SELECT schedule_anchor_at FROM reminder_state WHERE type = 'break'",
            [],
            |row| row.get(0),
        )?;
        let user_version: i64 =
            connection.pragma_query_value(None, "user_version", |row| row.get(0))?;

        assert_eq!(schedule_anchor_at.as_deref(), Some("2026-01-01T09:00:00Z"));
        assert_eq!(user_version, CURRENT_SCHEMA_VERSION);

        Ok(())
    }
}

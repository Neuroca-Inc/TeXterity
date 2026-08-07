use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use rusqlite::Connection;

use crate::{StorageError, StorageResult};

const LATEST_SCHEMA_VERSION: u32 = 1;

/// Information about a database preserved during corruption recovery.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecoveryInfo {
    /// Original path that could not be opened safely.
    pub original_path: PathBuf,
    /// Renamed copy retained for manual recovery.
    pub preserved_path: PathBuf,
    /// Integrity-check result or open error.
    pub reason: String,
}

/// Result of opening a durable progress database.
#[derive(Debug)]
pub struct OpenOutcome {
    /// Ready-to-use database.
    pub database: Database,
    /// Present when a corrupt file was preserved and a fresh database created.
    pub recovery: Option<RecoveryInfo>,
}

/// Synchronous SQLite connection owned by the application thread.
#[derive(Debug)]
pub struct Database {
    pub(crate) connection: Connection,
    path: Option<PathBuf>,
}

impl Database {
    /// Open a durable database, apply migrations, and preserve corrupt input.
    pub fn open(path: impl AsRef<Path>) -> StorageResult<OpenOutcome> {
        let path = path.as_ref().to_path_buf();
        match Self::open_checked(&path) {
            Ok(database) => Ok(OpenOutcome {
                database,
                recovery: None,
            }),
            Err(error) if path.exists() && error.indicates_corruption() => {
                let preserved_path = corrupt_copy_path(&path);
                std::fs::rename(&path, &preserved_path)?;
                let database = Self::open_checked(&path)?;
                Ok(OpenOutcome {
                    database,
                    recovery: Some(RecoveryInfo {
                        original_path: path,
                        preserved_path,
                        reason: error.to_string(),
                    }),
                })
            }
            Err(error) => Err(error),
        }
    }

    /// Open an isolated in-memory database for tests and ephemeral sessions.
    pub fn open_in_memory() -> StorageResult<Self> {
        let connection = Connection::open_in_memory()?;
        let mut database = Self {
            connection,
            path: None,
        };
        database.configure()?;
        database.migrate()?;
        Ok(database)
    }

    /// Return the durable database path, if any.
    pub fn path(&self) -> Option<&Path> {
        self.path.as_deref()
    }

    /// Run SQLite's full integrity check.
    pub fn integrity_check(&self) -> StorageResult<()> {
        let result: String = self
            .connection
            .query_row("PRAGMA integrity_check", [], |row| row.get(0))?;
        if result == "ok" {
            Ok(())
        } else {
            Err(StorageError::Corrupt(result))
        }
    }

    fn open_checked(path: &Path) -> StorageResult<Self> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let connection = Connection::open(path)?;
        let mut database = Self {
            connection,
            path: Some(path.to_path_buf()),
        };
        database.configure()?;
        database.integrity_check()?;
        database.migrate()?;
        Ok(database)
    }

    fn configure(&mut self) -> StorageResult<()> {
        self.connection.execute_batch(
            "PRAGMA foreign_keys = ON;\n\
             PRAGMA busy_timeout = 5000;\n\
             PRAGMA journal_mode = WAL;\n\
             PRAGMA synchronous = FULL;",
        )?;
        Ok(())
    }

    fn migrate(&mut self) -> StorageResult<()> {
        let current: u32 = self
            .connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))?;
        if current > LATEST_SCHEMA_VERSION {
            return Err(StorageError::Validation(format!(
                "database schema {current} is newer than supported schema {LATEST_SCHEMA_VERSION}"
            )));
        }
        if current == LATEST_SCHEMA_VERSION {
            return Ok(());
        }

        if current > 0 || self.has_existing_schema()? {
            self.backup_before_migration(current)?;
        }

        let transaction = self.connection.transaction()?;
        transaction.execute_batch(
            "CREATE TABLE IF NOT EXISTS schema_migrations (\n\
                 version INTEGER PRIMARY KEY,\n\
                 applied_at_ms INTEGER NOT NULL\n\
             );\n\
             CREATE TABLE IF NOT EXISTS profiles (\n\
                 id_json TEXT PRIMARY KEY,\n\
                 display_name TEXT NOT NULL DEFAULT 'Learner',\n\
                 created_at_ms INTEGER NOT NULL,\n\
                 last_used_at_ms INTEGER NOT NULL\n\
             );\n\
             CREATE TABLE IF NOT EXISTS settings (\n\
                 profile_id_json TEXT NOT NULL,\n\
                 key TEXT NOT NULL,\n\
                 value_json TEXT NOT NULL,\n\
                 PRIMARY KEY (profile_id_json, key)\n\
             );\n\
             CREATE TABLE IF NOT EXISTS lesson_progress (\n\
                 profile_id_json TEXT NOT NULL,\n\
                 lesson_id_json TEXT NOT NULL,\n\
                 payload_json TEXT NOT NULL,\n\
                 PRIMARY KEY (profile_id_json, lesson_id_json)\n\
             );\n\
             CREATE TABLE IF NOT EXISTS skill_progress (\n\
                 profile_id_json TEXT NOT NULL,\n\
                 skill_id_json TEXT NOT NULL,\n\
                 payload_json TEXT NOT NULL,\n\
                 PRIMARY KEY (profile_id_json, skill_id_json)\n\
             );\n\
             CREATE TABLE IF NOT EXISTS exercise_attempts (\n\
                 id_json TEXT PRIMARY KEY,\n\
                 profile_id_json TEXT NOT NULL,\n\
                 exercise_id_json TEXT NOT NULL,\n\
                 payload_json TEXT NOT NULL\n\
             );\n\
             CREATE INDEX IF NOT EXISTS exercise_attempts_profile_idx\n\
                 ON exercise_attempts(profile_id_json);\n\
             CREATE TABLE IF NOT EXISTS challenge_records (\n\
                 profile_id_json TEXT NOT NULL,\n\
                 record_id TEXT NOT NULL,\n\
                 payload_json TEXT NOT NULL,\n\
                 PRIMARY KEY (profile_id_json, record_id)\n\
             );\n\
             CREATE TABLE IF NOT EXISTS achievements (\n\
                 profile_id_json TEXT NOT NULL,\n\
                 achievement_id TEXT NOT NULL,\n\
                 payload_json TEXT NOT NULL,\n\
                 PRIMARY KEY (profile_id_json, achievement_id)\n\
             );\n\
             CREATE TABLE IF NOT EXISTS content_migrations (\n\
                 content_id TEXT PRIMARY KEY,\n\
                 applied_at_ms INTEGER NOT NULL\n\
             );",
        )?;
        transaction.execute(
            "INSERT INTO schema_migrations(version, applied_at_ms) VALUES (?1, ?2)",
            (LATEST_SCHEMA_VERSION, now_millis()),
        )?;
        transaction.pragma_update(None, "user_version", LATEST_SCHEMA_VERSION)?;
        transaction.commit()?;
        Ok(())
    }

    fn backup_before_migration(&self, schema_version: u32) -> StorageResult<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        let backup_path = path.with_extension(format!("v{schema_version}.bak"));
        self.connection.backup(
            rusqlite::MAIN_DB,
            &backup_path,
            None::<fn(rusqlite::backup::Progress)>,
        )?;
        Ok(())
    }

    fn has_existing_schema(&self) -> StorageResult<bool> {
        let count: u32 = self.connection.query_row(
            "SELECT COUNT(*) FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%'",
            [],
            |row| row.get(0),
        )?;
        Ok(count > 0)
    }
}

pub(crate) fn now_millis() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |duration| {
            i64::try_from(duration.as_millis()).unwrap_or(i64::MAX)
        })
}

fn corrupt_copy_path(path: &Path) -> PathBuf {
    let extension = format!("corrupt-{}", now_millis());
    path.with_extension(extension)
}

#[cfg(test)]
mod tests {
    use super::*;
    use tutor_core::{
        AttemptId, AttemptRecord, ExerciseId, HintLevel, Mode, ProfileId, SessionId,
        TimestampMillis,
    };

    #[test]
    fn in_memory_database_migrates_and_is_healthy() {
        let database = Database::open_in_memory().expect("database should open");
        database
            .integrity_check()
            .expect("database should be valid");
        let version: u32 = database
            .connection
            .query_row("PRAGMA user_version", [], |row| row.get(0))
            .expect("version should be readable");
        assert_eq!(version, LATEST_SCHEMA_VERSION);
    }

    #[test]
    fn corrupt_file_is_preserved() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let path = directory.path().join("progress.db");
        std::fs::write(&path, b"not sqlite").expect("fixture should write");

        let outcome = Database::open(&path).expect("recovery should create a database");
        let recovery = outcome.recovery.expect("recovery should be reported");
        assert!(recovery.preserved_path.exists());
        assert!(path.exists());
        outcome
            .database
            .integrity_check()
            .expect("replacement should be healthy");
    }

    #[test]
    fn version_zero_attempt_survives_migration_and_gets_a_backup() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let path = directory.path().join("progress.db");
        let attempt = AttemptRecord {
            id: AttemptId::from("attempt.pre-v1"),
            session_id: SessionId::from("session.pre-v1"),
            profile_id: ProfileId::from("profile.pre-v1"),
            exercise_id: ExerciseId::from("foundation.superscript.001"),
            content_version: 1,
            mode: Mode::Learning,
            started_at: TimestampMillis::new(1_000),
            response_ms: 900,
            correct: true,
            hint_level: HintLevel::None,
            submissions: 1,
            diagnostic_category: None,
        };
        let fixture = Connection::open(&path).expect("fixture database");
        fixture
            .execute_batch(
                "CREATE TABLE exercise_attempts (\n\
                     id_json TEXT PRIMARY KEY,\n\
                     profile_id_json TEXT NOT NULL,\n\
                     exercise_id_json TEXT NOT NULL,\n\
                     payload_json TEXT NOT NULL\n\
                 );\n\
                 PRAGMA user_version = 0;",
            )
            .expect("pre-v1 schema");
        fixture
            .execute(
                "INSERT INTO exercise_attempts VALUES (?1, ?2, ?3, ?4)",
                (
                    serde_json::to_string(&attempt.id).expect("attempt id"),
                    serde_json::to_string(&attempt.profile_id).expect("profile id"),
                    serde_json::to_string(&attempt.exercise_id).expect("exercise id"),
                    serde_json::to_string(&attempt).expect("attempt payload"),
                ),
            )
            .expect("pre-v1 attempt");
        drop(fixture);

        let outcome = Database::open(&path).expect("migration");
        assert!(outcome.recovery.is_none());
        assert_eq!(
            outcome
                .database
                .recent_attempts(&attempt.profile_id, 10)
                .expect("migrated attempts"),
            vec![attempt]
        );
        assert!(path.with_extension("v0.bak").exists());
    }

    #[test]
    fn newer_schema_is_reported_without_renaming_the_database() {
        let directory = tempfile::tempdir().expect("temporary directory");
        let path = directory.path().join("progress.db");
        let fixture = Connection::open(&path).expect("fixture database");
        fixture
            .pragma_update(None, "user_version", LATEST_SCHEMA_VERSION + 1)
            .expect("newer version fixture");
        drop(fixture);

        let error = Database::open(&path).expect_err("newer schema must be rejected");
        assert!(matches!(error, StorageError::Validation(_)));
        assert!(path.exists(), "unsupported data must remain in place");
        assert_eq!(
            std::fs::read_dir(directory.path())
                .expect("fixture directory")
                .count(),
            1,
            "unsupported schema must not be mislabeled as corruption"
        );
    }
}

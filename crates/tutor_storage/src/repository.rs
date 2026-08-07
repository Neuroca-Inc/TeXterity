use std::collections::BTreeMap;

use rusqlite::{OptionalExtension, Transaction, params};
use serde::Serialize;
use serde::de::DeserializeOwned;
use tutor_core::{AttemptRecord, LessonProgress, ProfileId, SkillProgress, TimestampMillis};

use crate::database::now_millis;
use crate::{Database, EXPORT_FORMAT_VERSION, ProfileExport, StorageError, StorageResult};

mod query;

/// High-level counts used by the Home and Progress screens.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ProgressSummary {
    /// Number of recorded submissions.
    pub attempts: usize,
    /// Number of completed lessons.
    pub completed_lessons: usize,
    /// Number of skills with persisted evidence.
    pub tracked_skills: usize,
    /// Number of unlocked achievements.
    pub achievements: usize,
}

/// Explicit scope for a confirmed reset operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResetScope {
    /// Attempts and derived learning progress, preserving settings.
    LearningProgress,
    /// Challenge records only.
    ChallengeRecords,
    /// All profile data except the profile row itself.
    AllProfileData,
}

impl Database {
    /// Ensure a profile row exists without changing its chosen display name.
    pub fn ensure_profile(&self, profile_id: &ProfileId, display_name: &str) -> StorageResult<()> {
        let key = json(profile_id)?;
        let now = now_millis();
        self.connection.execute(
            "INSERT INTO profiles(id_json, display_name, created_at_ms, last_used_at_ms)\n\
             VALUES (?1, ?2, ?3, ?3)\n\
             ON CONFLICT(id_json) DO UPDATE SET last_used_at_ms = excluded.last_used_at_ms",
            params![key, display_name, now],
        )?;
        Ok(())
    }

    /// Atomically persist an attempt and all mastery/lesson changes it caused.
    pub fn save_attempt_bundle(
        &mut self,
        attempt: &AttemptRecord,
        skills: &[SkillProgress],
        lesson: Option<&LessonProgress>,
    ) -> StorageResult<()> {
        let transaction = self.connection.transaction()?;
        ensure_profile_tx(&transaction, &attempt.profile_id)?;
        transaction.execute(
            "INSERT OR REPLACE INTO exercise_attempts\n\
             (id_json, profile_id_json, exercise_id_json, payload_json)\n\
             VALUES (?1, ?2, ?3, ?4)",
            params![
                json(&attempt.id)?,
                json(&attempt.profile_id)?,
                json(&attempt.exercise_id)?,
                json(attempt)?,
            ],
        )?;
        for skill in skills {
            transaction.execute(
                "INSERT OR REPLACE INTO skill_progress\n\
                 (profile_id_json, skill_id_json, payload_json) VALUES (?1, ?2, ?3)",
                params![
                    json(&skill.profile_id)?,
                    json(&skill.skill_id)?,
                    json(skill)?,
                ],
            )?;
        }
        if let Some(lesson) = lesson {
            transaction.execute(
                "INSERT OR REPLACE INTO lesson_progress\n\
                 (profile_id_json, lesson_id_json, payload_json) VALUES (?1, ?2, ?3)",
                params![
                    json(&lesson.profile_id)?,
                    json(&lesson.lesson_id)?,
                    json(lesson)?,
                ],
            )?;
        }
        transaction.commit()?;
        Ok(())
    }

    /// Store a typed setting as JSON.
    pub fn save_setting<T: Serialize>(
        &self,
        profile_id: &ProfileId,
        key: &str,
        value: &T,
    ) -> StorageResult<()> {
        self.ensure_profile(profile_id, "Learner")?;
        self.connection.execute(
            "INSERT OR REPLACE INTO settings(profile_id_json, key, value_json)\n\
             VALUES (?1, ?2, ?3)",
            params![json(profile_id)?, key, json(value)?],
        )?;
        Ok(())
    }

    /// Load a typed setting, returning `None` when no value exists.
    pub fn load_setting<T: DeserializeOwned>(
        &self,
        profile_id: &ProfileId,
        key: &str,
    ) -> StorageResult<Option<T>> {
        let payload: Option<String> = self
            .connection
            .query_row(
                "SELECT value_json FROM settings WHERE profile_id_json = ?1 AND key = ?2",
                params![json(profile_id)?, key],
                |row| row.get(0),
            )
            .optional()?;
        payload
            .map(|payload| serde_json::from_str(&payload).map_err(StorageError::from))
            .transpose()
    }

    /// Upsert an opaque, versioned challenge record.
    pub fn save_challenge_record<T: Serialize>(
        &self,
        profile_id: &ProfileId,
        record_id: &str,
        value: &T,
    ) -> StorageResult<()> {
        self.connection.execute(
            "INSERT OR REPLACE INTO challenge_records\n\
             (profile_id_json, record_id, payload_json) VALUES (?1, ?2, ?3)",
            params![json(profile_id)?, record_id, json(value)?],
        )?;
        Ok(())
    }

    /// Upsert an opaque, versioned achievement state.
    pub fn save_achievement<T: Serialize>(
        &self,
        profile_id: &ProfileId,
        achievement_id: &str,
        value: &T,
    ) -> StorageResult<()> {
        self.connection.execute(
            "INSERT OR REPLACE INTO achievements\n\
             (profile_id_json, achievement_id, payload_json) VALUES (?1, ?2, ?3)",
            params![json(profile_id)?, achievement_id, json(value)?],
        )?;
        Ok(())
    }

    /// Read the compact progress summary for a profile.
    pub fn progress_summary(&self, profile_id: &ProfileId) -> StorageResult<ProgressSummary> {
        let profile = json(profile_id)?;
        Ok(ProgressSummary {
            attempts: count(
                &self.connection,
                "SELECT COUNT(*) FROM exercise_attempts WHERE profile_id_json = ?1",
                &profile,
            )?,
            completed_lessons: count(
                &self.connection,
                "SELECT COUNT(*) FROM lesson_progress\n\
                 WHERE profile_id_json = ?1 AND json_extract(payload_json, '$.completed') = 1",
                &profile,
            )?,
            tracked_skills: count(
                &self.connection,
                "SELECT COUNT(*) FROM skill_progress WHERE profile_id_json = ?1",
                &profile,
            )?,
            achievements: count(
                &self.connection,
                "SELECT COUNT(*) FROM achievements WHERE profile_id_json = ?1",
                &profile,
            )?,
        })
    }

    /// Produce a documented JSON-compatible snapshot with no machine identifier.
    pub fn export_profile(&self, profile_id: &ProfileId) -> StorageResult<ProfileExport> {
        let profile = json(profile_id)?;
        Ok(ProfileExport {
            format_version: EXPORT_FORMAT_VERSION,
            exported_at: TimestampMillis::new(now_millis()),
            profile_id: profile_id.clone(),
            attempts: query_payloads(
                &self.connection,
                "SELECT payload_json FROM exercise_attempts WHERE profile_id_json = ?1 ORDER BY rowid",
                &profile,
            )?,
            skills: query_payloads(
                &self.connection,
                "SELECT payload_json FROM skill_progress WHERE profile_id_json = ?1 ORDER BY skill_id_json",
                &profile,
            )?,
            lessons: query_payloads(
                &self.connection,
                "SELECT payload_json FROM lesson_progress WHERE profile_id_json = ?1 ORDER BY lesson_id_json",
                &profile,
            )?,
            settings: query_settings(&self.connection, &profile)?,
            challenge_records: query_payloads(
                &self.connection,
                "SELECT payload_json FROM challenge_records WHERE profile_id_json = ?1 ORDER BY record_id",
                &profile,
            )?,
            achievements: query_payloads(
                &self.connection,
                "SELECT payload_json FROM achievements WHERE profile_id_json = ?1 ORDER BY achievement_id",
                &profile,
            )?,
        })
    }

    /// Replace one profile atomically from a validated export.
    pub fn import_profile(&mut self, export: &ProfileExport) -> StorageResult<()> {
        if export.format_version != EXPORT_FORMAT_VERSION {
            return Err(StorageError::UnsupportedVersion {
                found: export.format_version,
                expected: EXPORT_FORMAT_VERSION,
            });
        }
        export.validate().map_err(StorageError::Validation)?;

        let transaction = self.connection.transaction()?;
        let profile = json(&export.profile_id)?;
        clear_profile_tx(&transaction, &profile, ResetScope::AllProfileData)?;
        ensure_profile_tx(&transaction, &export.profile_id)?;
        for attempt in &export.attempts {
            transaction.execute(
                "INSERT INTO exercise_attempts\n\
                 (id_json, profile_id_json, exercise_id_json, payload_json) VALUES (?1, ?2, ?3, ?4)",
                params![
                    json(&attempt.id)?,
                    &profile,
                    json(&attempt.exercise_id)?,
                    json(attempt)?,
                ],
            )?;
        }
        for skill in &export.skills {
            transaction.execute(
                "INSERT INTO skill_progress\n\
                 (profile_id_json, skill_id_json, payload_json) VALUES (?1, ?2, ?3)",
                params![&profile, json(&skill.skill_id)?, json(skill)?],
            )?;
        }
        for lesson in &export.lessons {
            transaction.execute(
                "INSERT INTO lesson_progress\n\
                 (profile_id_json, lesson_id_json, payload_json) VALUES (?1, ?2, ?3)",
                params![&profile, json(&lesson.lesson_id)?, json(lesson)?],
            )?;
        }
        for (key, value) in &export.settings {
            transaction.execute(
                "INSERT INTO settings(profile_id_json, key, value_json) VALUES (?1, ?2, ?3)",
                params![&profile, key, json(value)?],
            )?;
        }
        insert_opaque_payloads(
            &transaction,
            "challenge_records",
            &profile,
            &export.challenge_records,
        )?;
        insert_opaque_payloads(&transaction, "achievements", &profile, &export.achievements)?;
        transaction.commit()?;
        Ok(())
    }

    /// Clear exactly the caller-confirmed profile scope in one transaction.
    pub fn reset_profile(
        &mut self,
        profile_id: &ProfileId,
        scope: ResetScope,
    ) -> StorageResult<()> {
        let transaction = self.connection.transaction()?;
        clear_profile_tx(&transaction, &json(profile_id)?, scope)?;
        transaction.commit()?;
        Ok(())
    }
}

fn json<T: Serialize + ?Sized>(value: &T) -> StorageResult<String> {
    Ok(serde_json::to_string(value)?)
}

fn ensure_profile_tx(transaction: &Transaction<'_>, profile_id: &ProfileId) -> StorageResult<()> {
    let now = now_millis();
    transaction.execute(
        "INSERT OR IGNORE INTO profiles(id_json, display_name, created_at_ms, last_used_at_ms)\n\
         VALUES (?1, 'Learner', ?2, ?2)",
        params![json(profile_id)?, now],
    )?;
    Ok(())
}

fn clear_profile_tx(
    transaction: &Transaction<'_>,
    profile: &str,
    scope: ResetScope,
) -> StorageResult<()> {
    let tables: &[&str] = match scope {
        ResetScope::LearningProgress => &["exercise_attempts", "lesson_progress", "skill_progress"],
        ResetScope::ChallengeRecords => &["challenge_records"],
        ResetScope::AllProfileData => &[
            "exercise_attempts",
            "lesson_progress",
            "skill_progress",
            "challenge_records",
            "achievements",
            "settings",
        ],
    };
    for table in tables {
        transaction.execute(
            &format!("DELETE FROM {table} WHERE profile_id_json = ?1"),
            [profile],
        )?;
    }
    Ok(())
}

fn count(connection: &rusqlite::Connection, sql: &str, profile: &str) -> StorageResult<usize> {
    let value: i64 = connection.query_row(sql, [profile], |row| row.get(0))?;
    usize::try_from(value)
        .map_err(|_| StorageError::Validation("database returned a negative count".to_owned()))
}

fn query_payloads<T: DeserializeOwned>(
    connection: &rusqlite::Connection,
    sql: &str,
    profile: &str,
) -> StorageResult<Vec<T>> {
    let mut statement = connection.prepare(sql)?;
    let payloads = statement
        .query_map([profile], |row| row.get::<_, String>(0))?
        .collect::<Result<Vec<_>, _>>()?;
    payloads
        .into_iter()
        .map(|payload| serde_json::from_str(&payload).map_err(StorageError::from))
        .collect()
}

fn query_settings(
    connection: &rusqlite::Connection,
    profile: &str,
) -> StorageResult<BTreeMap<String, serde_json::Value>> {
    let mut statement = connection
        .prepare("SELECT key, value_json FROM settings WHERE profile_id_json = ?1 ORDER BY key")?;
    let rows = statement
        .query_map([profile], |row| {
            Ok((row.get::<_, String>(0)?, row.get::<_, String>(1)?))
        })?
        .collect::<Result<Vec<_>, _>>()?;
    rows.into_iter()
        .map(|(key, payload)| {
            serde_json::from_str(&payload)
                .map(|value| (key, value))
                .map_err(StorageError::from)
        })
        .collect()
}

fn insert_opaque_payloads(
    transaction: &Transaction<'_>,
    table: &str,
    profile: &str,
    payloads: &[serde_json::Value],
) -> StorageResult<()> {
    let id_column = if table == "achievements" {
        "achievement_id"
    } else {
        "record_id"
    };
    for (index, payload) in payloads.iter().enumerate() {
        let identifier = payload
            .get("id")
            .and_then(serde_json::Value::as_str)
            .map_or_else(|| format!("imported-{index:06}"), ToOwned::to_owned);
        transaction.execute(
            &format!(
                "INSERT INTO {table}(profile_id_json, {id_column}, payload_json) VALUES (?1, ?2, ?3)"
            ),
            params![profile, identifier, json(payload)?],
        )?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn profile() -> ProfileId {
        ProfileId::from("test-profile")
    }

    #[test]
    fn settings_round_trip() {
        let database = Database::open_in_memory().expect("database");
        database
            .save_setting(&profile(), "theme", &"dark")
            .expect("save setting");
        let loaded: Option<String> = database
            .load_setting(&profile(), "theme")
            .expect("load setting");
        assert_eq!(loaded.as_deref(), Some("dark"));
    }

    #[test]
    fn reset_requires_an_explicit_scope_at_the_api_boundary() {
        let mut database = Database::open_in_memory().expect("database");
        database
            .save_setting(&profile(), "theme", &"dark")
            .expect("save setting");
        database
            .reset_profile(&profile(), ResetScope::LearningProgress)
            .expect("reset learning progress");
        let loaded: Option<String> = database
            .load_setting(&profile(), "theme")
            .expect("load setting");
        assert_eq!(loaded.as_deref(), Some("dark"));
    }
}

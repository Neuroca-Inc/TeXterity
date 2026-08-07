//! Read models used to reconstruct the local-first application state.

use rusqlite::{OptionalExtension, params};
use serde::de::DeserializeOwned;
use tutor_core::{AttemptRecord, LessonProgress, ProfileId, SkillProgress};

use crate::{Database, StorageError, StorageResult};

use super::{json, query_payloads};

impl Database {
    /// Load every persisted skill record for a profile in stable ID order.
    pub fn load_skill_progress(&self, profile_id: &ProfileId) -> StorageResult<Vec<SkillProgress>> {
        query_payloads(
            &self.connection,
            "SELECT payload_json FROM skill_progress \
             WHERE profile_id_json = ?1 ORDER BY skill_id_json",
            &json(profile_id)?,
        )
    }

    /// Load every lesson-completion record for a profile in stable ID order.
    pub fn load_lesson_progress(
        &self,
        profile_id: &ProfileId,
    ) -> StorageResult<Vec<LessonProgress>> {
        query_payloads(
            &self.connection,
            "SELECT payload_json FROM lesson_progress \
             WHERE profile_id_json = ?1 ORDER BY lesson_id_json",
            &json(profile_id)?,
        )
    }

    /// Load newest attempts first, bounded to protect the UI from unbounded reads.
    pub fn recent_attempts(
        &self,
        profile_id: &ProfileId,
        limit: usize,
    ) -> StorageResult<Vec<AttemptRecord>> {
        let limit = limit.min(1_000);
        if limit == 0 {
            return Ok(Vec::new());
        }
        let mut statement = self.connection.prepare(
            "SELECT payload_json FROM exercise_attempts \
             WHERE profile_id_json = ?1 ORDER BY rowid DESC LIMIT ?2",
        )?;
        let rows = statement
            .query_map(
                params![json(profile_id)?, i64::try_from(limit).unwrap_or(1_000)],
                |row| row.get::<_, String>(0),
            )?
            .collect::<Result<Vec<_>, _>>()?;
        rows.into_iter()
            .map(|payload| serde_json::from_str(&payload).map_err(StorageError::from))
            .collect()
    }

    /// Load one versioned challenge record by its stable record key.
    pub fn load_challenge_record<T: DeserializeOwned>(
        &self,
        profile_id: &ProfileId,
        record_id: &str,
    ) -> StorageResult<Option<T>> {
        let payload: Option<String> = self
            .connection
            .query_row(
                "SELECT payload_json FROM challenge_records \
                 WHERE profile_id_json = ?1 AND record_id = ?2",
                params![json(profile_id)?, record_id],
                |row| row.get(0),
            )
            .optional()?;
        payload
            .map(|payload| serde_json::from_str(&payload).map_err(StorageError::from))
            .transpose()
    }

    /// Load all opaque achievement payloads for display and evaluation.
    pub fn load_achievements<T: DeserializeOwned>(
        &self,
        profile_id: &ProfileId,
    ) -> StorageResult<Vec<T>> {
        query_payloads(
            &self.connection,
            "SELECT payload_json FROM achievements \
             WHERE profile_id_json = ?1 ORDER BY achievement_id",
            &json(profile_id)?,
        )
    }
}

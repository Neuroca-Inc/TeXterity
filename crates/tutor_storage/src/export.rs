use std::collections::BTreeMap;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use tutor_core::{AttemptRecord, LessonProgress, ProfileId, SkillProgress, TimestampMillis};

use crate::database::now_millis;
use crate::{StorageError, StorageResult};

/// Current JSON interchange format.
pub const EXPORT_FORMAT_VERSION: u32 = 1;

/// Documented, machine-independent progress interchange format.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProfileExport {
    /// Interchange schema version.
    pub format_version: u32,
    /// UTC milliseconds at which the export was created.
    pub exported_at: TimestampMillis,
    /// Profile represented by every payload in this document.
    pub profile_id: ProfileId,
    /// Persisted exercise attempts. Raw learner answers are intentionally absent.
    pub attempts: Vec<AttemptRecord>,
    /// Per-skill learning evidence.
    pub skills: Vec<SkillProgress>,
    /// Per-lesson progress.
    pub lessons: Vec<LessonProgress>,
    /// User settings stored under stable keys.
    pub settings: BTreeMap<String, serde_json::Value>,
    /// Versioned challenge payloads.
    pub challenge_records: Vec<serde_json::Value>,
    /// Versioned achievement payloads.
    pub achievements: Vec<serde_json::Value>,
}

impl ProfileExport {
    /// Validate invariants before an import transaction starts.
    pub fn validate(&self) -> Result<(), String> {
        if self.format_version != EXPORT_FORMAT_VERSION {
            return Err(format!(
                "format version {} is not supported",
                self.format_version
            ));
        }

        let expected =
            serde_json::to_string(&self.profile_id).map_err(|error| error.to_string())?;
        let all_match = self
            .attempts
            .iter()
            .map(|item| &item.profile_id)
            .chain(self.skills.iter().map(|item| &item.profile_id))
            .chain(self.lessons.iter().map(|item| &item.profile_id))
            .all(|profile_id| {
                serde_json::to_string(profile_id).is_ok_and(|actual| actual == expected)
            });

        if !all_match {
            return Err("an item belongs to a different profile".to_owned());
        }
        Ok(())
    }

    /// Decode and validate a bounded JSON export file.
    pub fn read(path: impl AsRef<Path>) -> StorageResult<Self> {
        const MAX_EXPORT_BYTES: u64 = 64 * 1024 * 1024;
        let path = path.as_ref();
        let file = std::fs::File::open(path)?;
        let size = file.metadata()?.len();
        if size > MAX_EXPORT_BYTES {
            return Err(StorageError::Validation(format!(
                "export is {size} bytes; maximum is {MAX_EXPORT_BYTES}"
            )));
        }
        let capacity = usize::try_from(size).unwrap_or(0);
        let mut bytes = Vec::with_capacity(capacity);
        file.take(MAX_EXPORT_BYTES.saturating_add(1))
            .read_to_end(&mut bytes)?;
        let export: Self = serde_json::from_slice(&bytes)?;
        if export.format_version != EXPORT_FORMAT_VERSION {
            return Err(StorageError::UnsupportedVersion {
                found: export.format_version,
                expected: EXPORT_FORMAT_VERSION,
            });
        }
        export.validate().map_err(StorageError::Validation)?;
        Ok(export)
    }

    /// Write pretty JSON atomically, preserving an existing destination as a
    /// timestamped sibling rather than risking progress loss.
    pub fn write_atomic(&self, path: impl AsRef<Path>) -> StorageResult<Option<PathBuf>> {
        self.validate().map_err(StorageError::Validation)?;
        let path = path.as_ref();
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let temporary = path.with_extension(format!("tmp-{}", now_millis()));
        let mut file = std::fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&temporary)?;
        serde_json::to_writer_pretty(&mut file, self)?;
        file.write_all(b"\n")?;
        file.sync_all()?;
        drop(file);

        let preserved = if path.exists() {
            let previous = path.with_extension(format!("previous-{}", now_millis()));
            std::fs::rename(path, &previous)?;
            Some(previous)
        } else {
            None
        };

        if let Err(error) = std::fs::rename(&temporary, path) {
            if let Some(previous) = &preserved {
                let _ = std::fs::rename(previous, path);
            }
            return Err(StorageError::Io(error));
        }
        Ok(preserved)
    }
}

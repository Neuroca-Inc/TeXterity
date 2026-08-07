#![forbid(unsafe_code)]
//! Transactional, local-first SQLite persistence.
//!
//! This crate stores domain DTOs from [`tutor_core`] as versioned JSON payloads
//! inside a relational schema. That keeps database rows private to this crate
//! while retaining searchable profile, lesson, skill, and exercise keys.

mod database;
mod error;
mod export;
mod repository;

pub use database::{Database, OpenOutcome, RecoveryInfo};
pub use error::{StorageError, StorageResult};
pub use export::{EXPORT_FORMAT_VERSION, ProfileExport};
pub use repository::{ProgressSummary, ResetScope};

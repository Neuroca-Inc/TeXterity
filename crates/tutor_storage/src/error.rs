use thiserror::Error;

/// Result type for local storage operations.
pub type StorageResult<T> = Result<T, StorageError>;

/// Recoverable failures produced by the storage boundary.
#[derive(Debug, Error)]
pub enum StorageError {
    /// SQLite rejected an operation.
    #[error("local progress database failed: {0}")]
    Sqlite(#[from] rusqlite::Error),
    /// JSON interchange data was invalid.
    #[error("progress data is invalid: {0}")]
    Json(#[from] serde_json::Error),
    /// A filesystem operation failed.
    #[error("progress file operation failed: {0}")]
    Io(#[from] std::io::Error),
    /// An import used a format newer or older than this application supports.
    #[error("unsupported progress export version {found}; expected {expected}")]
    UnsupportedVersion { found: u32, expected: u32 },
    /// Integrity checking determined that the database cannot be trusted.
    #[error("the progress database is corrupt: {0}")]
    Corrupt(String),
    /// Import validation failed before any rows were changed.
    #[error("progress import was rejected: {0}")]
    Validation(String),
}

impl StorageError {
    pub(crate) fn indicates_corruption(&self) -> bool {
        match self {
            Self::Corrupt(_) => true,
            Self::Sqlite(rusqlite::Error::SqliteFailure(error, _)) => matches!(
                error.code,
                rusqlite::ErrorCode::DatabaseCorrupt | rusqlite::ErrorCode::NotADatabase
            ),
            _ => false,
        }
    }
}

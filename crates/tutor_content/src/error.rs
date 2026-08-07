use std::path::PathBuf;

use thiserror::Error;

/// Result type for content operations.
pub type ContentResult<T> = Result<T, ContentError>;

/// One precise validation failure.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidationIssue {
    /// Stable issue category.
    pub code: &'static str,
    /// Content ID when available.
    pub content_id: Option<String>,
    /// Source file when available.
    pub path: Option<PathBuf>,
    /// Author-facing explanation and repair direction.
    pub message: String,
}

/// Complete validation result; authors receive all independent failures at once.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ValidationReport {
    /// Discovered issues in deterministic order.
    pub issues: Vec<ValidationIssue>,
}

impl ValidationReport {
    /// Whether no validation issue was found.
    pub fn is_ok(&self) -> bool {
        self.issues.is_empty()
    }

    /// Number of failures.
    pub fn len(&self) -> usize {
        self.issues.len()
    }

    /// Whether no validation issue was found.
    pub fn is_empty(&self) -> bool {
        self.issues.is_empty()
    }
}

/// Loading or validation failure at the content boundary.
#[derive(Debug, Error)]
pub enum ContentError {
    /// A content file could not be read.
    #[error("could not read content file {}: {source}", path.display())]
    Read {
        path: PathBuf,
        source: std::io::Error,
    },
    /// A TOML document did not match its content model.
    #[error("invalid TOML content in {}: {source}", path.display())]
    Toml {
        path: PathBuf,
        source: toml::de::Error,
    },
    /// A custom pack escaped its declared root or used a forbidden path.
    #[error("unsafe content path: {0}")]
    UnsafePath(PathBuf),
    /// A custom pack exceeded a bounded resource limit.
    #[error("content pack exceeds limit: {0}")]
    Limit(String),
    /// Validation found one or more authoring errors.
    #[error("content validation failed with {} issue(s)", .0.len())]
    Validation(ValidationReport),
}

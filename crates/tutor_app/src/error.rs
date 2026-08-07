use std::path::PathBuf;

use thiserror::Error;

pub type AppResult<T> = Result<T, AppError>;

/// Failures translated into stable user-facing messages by the app shell.
#[derive(Debug, Error)]
pub enum AppError {
    #[error("content could not be loaded: {0}")]
    Content(#[from] tutor_content::ContentError),
    #[error("progress could not be stored: {0}")]
    Storage(#[from] tutor_storage::StorageError),
    #[error("the learning session could not continue: {0}")]
    Core(#[from] tutor_core::CoreError),
    #[error("the formula could not be displayed: {0}")]
    Render(#[from] tutor_renderer_ratex::RenderError),
    #[error("formula source is invalid: {0}")]
    Latex(#[from] tutor_latex::DiagnosticSet),
    #[error("application data directory is unavailable")]
    DataDirectoryUnavailable,
    #[error("content item `{0}` no longer exists")]
    MissingContent(String),
    #[error("unknown authored notation profile `{0}`")]
    UnknownNotationProfile(String),
    #[error("no exercises are available for {0}")]
    NoExercises(String),
    #[error("complete the guided Tutorial steps before entering a production answer")]
    TutorialPreludeIncomplete,
    #[error("could not prepare application path {path}: {source}")]
    CreateDirectory {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("a persistence effect was incomplete: {0}")]
    IncompletePersistence(&'static str),
    #[error("the import belongs to profile `{found}`, not the active profile `{expected}`")]
    ImportProfileMismatch { found: String, expected: String },
    #[error("mastery data could not be updated: {0}")]
    Mastery(#[from] tutor_core::MasteryConfigError),
    #[error("practice selection failed: {0}")]
    Selection(#[from] tutor_core::SelectionError),
    #[error("diagnostics export failed: {0}")]
    Diagnostics(String),
}

impl AppError {
    /// Short, non-technical presentation suitable for the persistent error bar.
    pub fn user_message(&self) -> String {
        match self {
            Self::Render(_) => {
                "This formula is not available in the pinned native renderer. The exercise was not replaced with plain text.".to_owned()
            }
            Self::Storage(_) => {
                "Progress could not be saved. Your current answer is still on screen; verify the data directory and try again.".to_owned()
            }
            Self::Latex(diagnostics) => diagnostics
                .first()
                .map_or_else(|| "The formula source is invalid.".to_owned(), |item| item.message.clone()),
            _ => self.to_string(),
        }
    }
}

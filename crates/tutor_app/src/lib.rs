#![forbid(unsafe_code)]
//! Native application shell and effect executor for TeXterity.
//!
//! The UI in this crate is deliberately thin: every learning transition goes
//! through `tutor_core`, every answer through `tutor_latex`, every formula
//! through the RaTeX adapter, and every durable update through
//! `tutor_storage`.

mod app;
pub mod assets;
mod bootstrap;
mod clock;
mod diagnostics;
mod effects;
mod error;
mod formula;
mod planner;
mod runtime;
mod screens;
pub mod settings;
mod snapshot;
mod sound;
pub mod theme;
mod tutorial;
mod widgets;

pub use app::TutorApp;
pub use bootstrap::{AppPaths, headless_self_check};
pub use error::{AppError, AppResult};
pub use formula::{FormulaInteraction, PreparedFormula, prepare_reference_layout};
pub use runtime::{Feedback, TutorRuntime};
pub use snapshot::RuntimeSnapshot;
pub use tutorial::{TutorialStage, TutorialState};

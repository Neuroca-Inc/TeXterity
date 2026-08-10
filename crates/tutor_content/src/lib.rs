#![forbid(unsafe_code)]
//! Immutable curriculum loading, indexing, and validation.

mod error;
mod index;
mod load;
mod model;
mod validate;

pub use error::{ContentError, ContentResult, ValidationIssue, ValidationReport};
pub use index::ContentCatalog;
pub use load::{ContentLimits, load_custom_pack};
pub use model::{
    CapabilityAsset, Challenge, CommandArgumentAsset, CommandAsset, CommandExampleAsset,
    ContentMode, EndlessPool, Exercise, ExerciseContract, ExerciseStrictness, Lesson, NodeHint,
    RenderSurface, Skill, SkillEvidence, SupportStatus, TutorialStep,
};
pub use validate::{FormulaValidator, ScanFormulaValidator};

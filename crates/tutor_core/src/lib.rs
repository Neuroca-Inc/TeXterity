//! Pure domain model for TeXterity.
//!
//! This crate owns deterministic session flow, practice selection, mastery,
//! scoring, achievements, and persistence-facing data-transfer objects.  It
//! deliberately has no GUI, renderer, database, clock, or operating-system
//! dependency.  Callers supply time and randomness explicitly, then execute
//! the effects returned by [`reduce`].

#![forbid(unsafe_code)]

pub mod achievement;
pub mod focus;
pub mod ids;
pub mod mastery;
pub mod mode;
pub mod persistence;
pub mod reducer;
pub mod scoring;
pub mod selection;
pub mod session;
pub mod time;

pub use achievement::{
    AchievementDefinition, AchievementMetrics, AchievementRecord, AchievementRule,
    AchievementUnlock, builtin_achievements, evaluate_achievements,
};
pub use focus::{FocusConfig, FocusPlan, FocusReason, FocusRecommendation, recommend_focus};
pub use ids::{
    AchievementId, AttemptId, ChallengeId, CommandId, ExerciseId, LessonId, ProfileId, SessionId,
    SkillId,
};
pub use mastery::{
    AttemptEvidence, AttemptEvidenceInput, MasteryConfig, MasteryConfigError, ReviewStage,
    SkillProgress,
};
pub use mode::{AppRoute, EndlessVariant, HintLevel, Mode};
pub use persistence::{
    AttemptRecord, ChallengeRecord, ChallengeResult, DiagnosticCategory, LessonProgress,
};
pub use reducer::{AppAction, AppEffect, AppModel, CoreError, GradeOutcome, reduce};
pub use scoring::{ScoreBreakdown, ScoreState, ScoringConfig, score_correct};
pub use selection::{
    ExerciseCandidate, RandomSource, SeededRng, SelectionError, SelectionFactors, SelectionState,
    Selector, SelectorConfig,
};
pub use session::{
    PendingSubmission, SessionExercise, SessionModel, SessionPhase, SessionPlan, SessionResult,
};
pub use time::TimestampMillis;

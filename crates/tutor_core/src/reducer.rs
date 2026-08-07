//! Explicit, I/O-free application state reduction.

mod answer;
mod lifecycle;

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{
    AppRoute, AttemptEvidenceInput, AttemptId, AttemptRecord, ChallengeResult, DiagnosticCategory,
    ExerciseId, HintLevel, LessonId, ProfileId, SessionExercise, SessionId, SessionModel,
    SessionPhase, SessionPlan, SessionResult, SkillId, TimestampMillis,
};

use self::answer::{apply_grade, change_answer, fill_answer, submit_answer, use_hint};
use self::lifecycle::{
    abandon_session, advance_exercise, append_exercises, finish_endless, pause_session,
    resume_session, start_session,
};

/// Complete top-level domain state owned by the native app shell.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct AppModel {
    /// Current screen.
    pub route: AppRoute,
    /// Active or most recently terminal session state.
    pub session: Option<SessionModel>,
    /// Most recent completed result.
    pub last_result: Option<SessionResult>,
}

/// Result returned by the language subsystem for one pending submission.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct GradeOutcome {
    /// Stable attempt identifier generated outside the pure reducer.
    pub attempt_id: AttemptId,
    /// Whether structural comparison accepted the source.
    pub correct: bool,
    /// Smallest reliable diagnostic for an incorrect answer.
    pub diagnostic_category: Option<DiagnosticCategory>,
}

/// Every domain transition accepted by [`reduce`].
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AppAction {
    /// Navigate outside an active transition.
    Navigate(AppRoute),
    /// Ask the content boundary to resolve a lesson into a session plan.
    StartLesson(LessonId),
    /// Begin a fully resolved session.
    StartSession(SessionPlan),
    /// Extend the current Endless buffer.
    AppendExercises(Vec<SessionExercise>),
    /// Replace the source input.
    AnswerChanged(String),
    /// Submit current source for grading.
    SubmitAnswer {
        /// Active response duration with excluded intervals removed.
        response_ms: u64,
        /// Advance immediately if the asynchronous result is correct.
        advance_when_correct: bool,
    },
    /// Apply the language subsystem's result.
    AnswerEvaluated {
        /// Grade and diagnostic.
        outcome: GradeOutcome,
        /// Wall-clock evaluation time.
        evaluated_at: TimestampMillis,
    },
    /// Reveal only a construct's name.
    RevealRegionName,
    /// Reveal one construct's exact source.
    RevealRegionSyntax,
    /// Reveal the complete canonical expression.
    RevealWholeGuide,
    /// Explicitly fill the answer in Tutorial mode.
    FillAnswer(String),
    /// Move from correct feedback to the next buffered prompt.
    AdvanceExercise {
        /// Wall-clock time at which the next prompt becomes stable.
        prompt_started_at: TimestampMillis,
    },
    /// Pause an active prompt or feedback state.
    PauseSession,
    /// Restore the state that preceded a pause.
    ResumeSession,
    /// Leave a session without a completed result.
    AbandonSession,
    /// Voluntarily finish Endless practice.
    FinishSession {
        /// Wall-clock finish time.
        finished_at: TimestampMillis,
    },
}

impl AppAction {
    fn name(&self) -> &'static str {
        match self {
            Self::Navigate(_) => "navigate",
            Self::StartLesson(_) => "start_lesson",
            Self::StartSession(_) => "start_session",
            Self::AppendExercises(_) => "append_exercises",
            Self::AnswerChanged(_) => "answer_changed",
            Self::SubmitAnswer { .. } => "submit_answer",
            Self::AnswerEvaluated { .. } => "answer_evaluated",
            Self::RevealRegionName => "reveal_region_name",
            Self::RevealRegionSyntax => "reveal_region_syntax",
            Self::RevealWholeGuide => "reveal_whole_guide",
            Self::FillAnswer(_) => "fill_answer",
            Self::AdvanceExercise { .. } => "advance_exercise",
            Self::PauseSession => "pause_session",
            Self::ResumeSession => "resume_session",
            Self::AbandonSession => "abandon_session",
            Self::FinishSession { .. } => "finish_session",
        }
    }
}

/// Work that an application boundary executes after a successful reduction.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AppEffect {
    /// Load and validate content for a requested lesson.
    LoadLesson(LessonId),
    /// Structurally grade source; raw source is intentionally transient.
    GradeAnswer {
        /// Session containing the prompt.
        session_id: SessionId,
        /// Exercise whose authored targets should be loaded.
        exercise_id: ExerciseId,
        /// Learner source.
        answer: String,
    },
    /// Persist one evaluated submission transactionally.
    PersistAttempt(AttemptRecord),
    /// Apply the same evidence to every target skill through `SkillProgress`.
    ApplySkillEvidence {
        /// Owning profile.
        profile_id: ProfileId,
        /// Skills receiving evidence.
        skill_ids: Vec<SkillId>,
        /// Evidence inputs.
        input: AttemptEvidenceInput,
        /// Wall-clock practice time.
        practiced_at: TimestampMillis,
    },
    /// Persist or instrument a hint event without storing learner source.
    HintUsed {
        /// Active session.
        session_id: SessionId,
        /// Current exercise.
        exercise_id: ExerciseId,
        /// Assistance strength.
        level: HintLevel,
    },
    /// Refill an exhausted Endless buffer through deterministic selection.
    RequestMoreExercises {
        /// Active session.
        session_id: SessionId,
        /// Suggested batch size.
        count: usize,
    },
    /// Persist and present a terminal session result.
    SessionCompleted(SessionResult),
    /// Update clean challenge records.
    ChallengeCompleted(ChallengeResult),
    /// Record an abandonment if the application keeps such diagnostics.
    SessionAbandoned(SessionId),
}

/// A rejected domain transition or invalid plan.
#[derive(Clone, Debug, Error, Eq, PartialEq)]
pub enum CoreError {
    /// An action required an active session.
    #[error("{0} requires an active session")]
    NoActiveSession(&'static str),
    /// A transition was incompatible with the current lifecycle phase.
    #[error("action {action} is invalid while session is {phase:?}")]
    InvalidTransition {
        /// Stable action name.
        action: &'static str,
        /// Current phase.
        phase: SessionPhase,
    },
    /// Starting a session would discard an active one.
    #[error("cannot start a new session while another session is active")]
    SessionAlreadyActive,
    /// A session plan had no prompt.
    #[error("session plan must contain at least one exercise")]
    EmptySessionPlan,
    /// A session exercise did not target any skill.
    #[error("session exercise {0} must target at least one skill")]
    ExerciseWithoutSkills(ExerciseId),
    /// Challenge mode lacked its curated challenge ID.
    #[error("challenge mode requires a challenge identifier")]
    MissingChallengeId,
    /// An invalid zero error limit was supplied.
    #[error("Endless error limit must be greater than zero")]
    InvalidErrorLimit,
    /// The active mode forbids hints.
    #[error("hints are disabled for this session")]
    HintsDisabled,
    /// Filled answer was requested outside Tutorial.
    #[error("Fill Answer is available only in Tutorial mode")]
    FillAnswerOutsideTutorial,
    /// Endless-only behavior was requested in another mode.
    #[error("{0} is available only in Endless mode")]
    EndlessOnly(&'static str),
    /// An internal session invariant was absent instead of being guessed.
    #[error("session invariant failed: {0}")]
    InvalidSessionInvariant(&'static str),
}

/// Applies one action transactionally and returns external effects.
///
/// The function performs no I/O, reads no clock, and uses no implicit random
/// source. On error `model` is unchanged.
pub fn reduce(model: &mut AppModel, action: AppAction) -> Result<Vec<AppEffect>, CoreError> {
    let action_name = action.name();
    let mut next = model.clone();
    let effects = reduce_inner(&mut next, action, action_name)?;
    *model = next;
    Ok(effects)
}

fn reduce_inner(
    model: &mut AppModel,
    action: AppAction,
    action_name: &'static str,
) -> Result<Vec<AppEffect>, CoreError> {
    match action {
        AppAction::Navigate(route) => {
            model.route = route;
            Ok(Vec::new())
        }
        AppAction::StartLesson(lesson_id) => Ok(vec![AppEffect::LoadLesson(lesson_id)]),
        AppAction::StartSession(plan) => start_session(model, plan),
        AppAction::AppendExercises(exercises) => append_exercises(model, exercises, action_name),
        AppAction::AnswerChanged(answer) => change_answer(model, answer, action_name),
        AppAction::SubmitAnswer {
            response_ms,
            advance_when_correct,
        } => submit_answer(model, response_ms, advance_when_correct, action_name),
        AppAction::AnswerEvaluated {
            outcome,
            evaluated_at,
        } => apply_grade(model, outcome, evaluated_at, action_name),
        AppAction::RevealRegionName => use_hint(model, HintLevel::RegionNameOnly, action_name),
        AppAction::RevealRegionSyntax => use_hint(model, HintLevel::RegionSyntax, action_name),
        AppAction::RevealWholeGuide => use_hint(model, HintLevel::WholeGuide, action_name),
        AppAction::FillAnswer(answer) => fill_answer(model, answer, action_name),
        AppAction::AdvanceExercise { prompt_started_at } => {
            advance_exercise(model, prompt_started_at, action_name)
        }
        AppAction::PauseSession => pause_session(model, action_name),
        AppAction::ResumeSession => resume_session(model, action_name),
        AppAction::AbandonSession => abandon_session(model, action_name),
        AppAction::FinishSession { finished_at } => finish_endless(model, finished_at, action_name),
    }
}

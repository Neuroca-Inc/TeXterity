//! Session plans, lifecycle state, and result summaries.

use serde::{Deserialize, Serialize};

use crate::{
    ChallengeId, EndlessVariant, ExerciseId, HintLevel, LessonId, Mode, ProfileId, ScoreState,
    SessionId, SkillId, TimestampMillis,
};

/// One exercise in a fixed or buffered session plan.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SessionExercise {
    /// Stable authored exercise identifier.
    pub exercise_id: ExerciseId,
    /// Skills receiving evidence from an evaluated answer.
    pub skill_ids: Vec<SkillId>,
    /// Authored fluency target.
    pub target_time_ms: u64,
}

/// Fully resolved input for starting a domain session.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SessionPlan {
    /// Session identifier supplied by the application boundary.
    pub session_id: SessionId,
    /// Active learner profile.
    pub profile_id: ProfileId,
    /// User mode.
    pub mode: Mode,
    /// Lesson represented by this plan, when applicable.
    pub lesson_id: Option<LessonId>,
    /// Curated challenge represented by this plan, when applicable.
    pub challenge_id: Option<ChallengeId>,
    /// Content version used to resolve every exercise.
    pub content_version: u32,
    /// Wall-clock start used for persisted summaries.
    pub started_at: TimestampMillis,
    /// Fixed sequence or current Endless buffer.
    pub exercises: Vec<SessionExercise>,
    /// Hint policy for Endless; ignored by other modes.
    pub endless_variant: EndlessVariant,
    /// Optional number of incorrect submissions that ends Endless practice.
    pub endless_error_limit: Option<u32>,
}

/// Attempt lifecycle state reflected by the session screen.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum SessionPhase {
    /// Formula is stable and input has just received focus.
    PromptShown,
    /// Learner is editing source.
    AnswerEditing,
    /// Answer is awaiting structural grading.
    Submitted,
    /// Latest answer was incorrect; editing may resume.
    Incorrect,
    /// Correct feedback is visible and advance is allowed.
    FeedbackShown,
    /// Active timing is paused.
    Paused,
    /// User left without completing the session.
    Abandoned,
    /// Session reached its terminal results state.
    Completed,
}

impl SessionPhase {
    /// Returns whether this is a terminal lifecycle state.
    pub const fn is_terminal(self) -> bool {
        matches!(self, Self::Abandoned | Self::Completed)
    }
}

/// Submitted source held only until the language subsystem returns a grade.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct PendingSubmission {
    /// Learner source; this field is never copied into [`crate::AttemptRecord`].
    pub answer: String,
    /// Active response duration with excluded intervals already removed.
    pub response_ms: u64,
    /// Whether a correct result should advance immediately.
    pub advance_when_correct: bool,
}

/// Complete mutable state for one active session.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SessionModel {
    /// Immutable plan plus any appended Endless exercises.
    pub plan: SessionPlan,
    /// Index of the current exercise.
    pub current_index: usize,
    /// Current lifecycle phase.
    pub phase: SessionPhase,
    /// State to restore after a pause.
    pub phase_before_pause: Option<SessionPhase>,
    /// Current answer field contents.
    pub answer: String,
    /// Strongest assistance used on the current prompt.
    pub strongest_hint: HintLevel,
    /// Evaluated submissions for the current prompt.
    pub submissions_for_prompt: u32,
    /// Submission awaiting a grade.
    pub pending_submission: Option<PendingSubmission>,
    /// Wall-clock prompt start for the next persisted attempt.
    pub prompt_started_at: TimestampMillis,
    /// Scored-mode points and clean streaks.
    pub score: ScoreState,
    /// Prompts eventually completed correctly.
    pub correct_exercises: u32,
    /// Prompts completed correctly on their first submission.
    pub first_try_correct_exercises: u32,
    /// Incorrect submissions in this session.
    pub incorrect_submissions: u32,
    /// Active response time accumulated from submissions.
    pub active_response_ms: u64,
    /// Whether any assistance was used in the session.
    pub assisted: bool,
    /// Terminal wall-clock time.
    pub finished_at: Option<TimestampMillis>,
}

impl SessionModel {
    /// Builds initial state after the caller has validated the plan.
    pub(crate) fn new(plan: SessionPlan) -> Self {
        let prompt_started_at = plan.started_at;
        Self {
            plan,
            current_index: 0,
            phase: SessionPhase::PromptShown,
            phase_before_pause: None,
            answer: String::new(),
            strongest_hint: HintLevel::None,
            submissions_for_prompt: 0,
            pending_submission: None,
            prompt_started_at,
            score: ScoreState::default(),
            correct_exercises: 0,
            first_try_correct_exercises: 0,
            incorrect_submissions: 0,
            active_response_ms: 0,
            assisted: false,
            finished_at: None,
        }
    }

    /// Returns the currently displayed exercise.
    pub fn current_exercise(&self) -> Option<&SessionExercise> {
        self.plan.exercises.get(self.current_index)
    }

    /// Returns whether the current mode permits an explicit hint action.
    pub const fn hints_allowed(&self) -> bool {
        !(matches!(self.plan.mode, Mode::Endless)
            && matches!(self.plan.endless_variant, EndlessVariant::Clean))
    }

    /// Returns whether another buffered exercise follows the current one.
    pub fn has_next_exercise(&self) -> bool {
        self.current_index.saturating_add(1) < self.plan.exercises.len()
    }

    /// Returns how many distinct prompts were reached.
    pub fn prompts_reached(&self) -> u32 {
        let reached = if self.plan.exercises.is_empty() {
            0
        } else {
            self.current_index.saturating_add(1)
        };
        u32::try_from(reached).unwrap_or(u32::MAX)
    }

    /// Builds the immutable results summary for a terminal transition.
    pub(crate) fn result(&self, finished_at: TimestampMillis) -> SessionResult {
        SessionResult {
            session_id: self.plan.session_id.clone(),
            profile_id: self.plan.profile_id.clone(),
            mode: self.plan.mode,
            lesson_id: self.plan.lesson_id.clone(),
            challenge_id: self.plan.challenge_id.clone(),
            content_version: self.plan.content_version,
            started_at: self.plan.started_at,
            finished_at,
            active_response_ms: self.active_response_ms,
            correct_exercises: self.correct_exercises,
            first_try_correct_exercises: self.first_try_correct_exercises,
            prompts_reached: self.prompts_reached(),
            incorrect_submissions: self.incorrect_submissions,
            assisted: self.assisted,
            score: self.score.total,
            longest_clean_streak: self.score.longest_clean_streak,
        }
    }
}

/// Immutable results consumed by results, storage, and recommendation layers.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct SessionResult {
    /// Completed session.
    pub session_id: SessionId,
    /// Owning learner profile.
    pub profile_id: ProfileId,
    /// Mode that produced the result.
    pub mode: Mode,
    /// Lesson, when applicable.
    pub lesson_id: Option<LessonId>,
    /// Challenge, when applicable.
    pub challenge_id: Option<ChallengeId>,
    /// Content version used for the session.
    pub content_version: u32,
    /// Wall-clock start.
    pub started_at: TimestampMillis,
    /// Wall-clock finish.
    pub finished_at: TimestampMillis,
    /// Sum of active response durations.
    pub active_response_ms: u64,
    /// Prompts eventually answered correctly.
    pub correct_exercises: u32,
    /// Prompts answered correctly on the first submission.
    pub first_try_correct_exercises: u32,
    /// Prompts reached before completion or a voluntary Endless stop.
    pub prompts_reached: u32,
    /// Incorrect submissions.
    pub incorrect_submissions: u32,
    /// Whether any hint was used.
    pub assisted: bool,
    /// Final points.
    pub score: u64,
    /// Longest uninterrupted correct, unassisted streak.
    pub longest_clean_streak: u32,
}

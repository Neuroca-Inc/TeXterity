//! Storage-facing domain records without database representation leakage.

use serde::{Deserialize, Serialize};

use crate::{
    AttemptId, ChallengeId, ExerciseId, HintLevel, LessonId, Mode, ProfileId, SessionId,
    TimestampMillis,
};

/// Stable, coarse diagnostic categories persisted with attempts.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticCategory {
    /// The submitted source was empty.
    EmptyInput,
    /// Tokenization found an unfinished or otherwise invalid token.
    Lexical,
    /// Braces or delimiters were unbalanced.
    DelimiterMismatch,
    /// The learner used syntax outside the capability profile.
    UnsupportedCommand,
    /// A command or symbol differed from the target.
    WrongConstruct,
    /// A required argument was absent.
    MissingArgument,
    /// Nesting or script attachment differed from the target.
    WrongNesting,
    /// The source was valid but not a declared accepted structure.
    UnacceptedStructure,
}

/// One evaluated learner submission.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct AttemptRecord {
    /// Stable attempt identifier supplied by the application boundary.
    pub id: AttemptId,
    /// Session containing the attempt.
    pub session_id: SessionId,
    /// Owning learner profile.
    pub profile_id: ProfileId,
    /// Exercise that was answered.
    pub exercise_id: ExerciseId,
    /// Content version under which the exercise was interpreted.
    pub content_version: u32,
    /// Active user mode.
    pub mode: Mode,
    /// Wall-clock time at which the prompt became active.
    pub started_at: TimestampMillis,
    /// Active response duration after pause/guide exclusions.
    pub response_ms: u64,
    /// Whether structural grading accepted the answer.
    pub correct: bool,
    /// Strongest hint used before this submission.
    pub hint_level: HintLevel,
    /// Submission ordinal for the current prompt, starting at one.
    pub submissions: u32,
    /// Most useful persisted diagnostic for an incorrect answer.
    pub diagnostic_category: Option<DiagnosticCategory>,
}

/// Persistable completion state for one lesson and profile.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct LessonProgress {
    /// Owning learner profile.
    pub profile_id: ProfileId,
    /// Lesson being tracked.
    pub lesson_id: LessonId,
    /// Most recently observed content version.
    pub content_version: u32,
    /// Number of completed tutorial or exercise steps.
    pub completed_steps: u32,
    /// Total known steps in this content version.
    pub total_steps: u32,
    /// Whether the lesson's completion gate was reached.
    pub completed: bool,
    /// Most recent practice time.
    pub last_practiced_at: Option<TimestampMillis>,
    /// First completion time, retained across later reviews.
    pub completed_at: Option<TimestampMillis>,
}

impl LessonProgress {
    /// Creates an unstarted lesson record.
    pub fn new(
        profile_id: ProfileId,
        lesson_id: LessonId,
        content_version: u32,
        total_steps: u32,
    ) -> Self {
        Self {
            profile_id,
            lesson_id,
            content_version,
            completed_steps: 0,
            total_steps,
            completed: false,
            last_practiced_at: None,
            completed_at: None,
        }
    }

    /// Records monotonic progress and preserves the first completion time.
    pub fn record_steps(&mut self, completed_steps: u32, at: TimestampMillis) {
        self.completed_steps = self
            .completed_steps
            .max(completed_steps)
            .min(self.total_steps);
        self.last_practiced_at = Some(at);
        if self.total_steps > 0 && self.completed_steps == self.total_steps {
            self.completed = true;
            self.completed_at.get_or_insert(at);
        }
    }
}

/// Summary of a completed challenge run.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ChallengeResult {
    /// Curated challenge that was run.
    pub challenge_id: ChallengeId,
    /// Whether the fixed sequence reached its end.
    pub completed: bool,
    /// Elapsed active time for the complete run.
    pub elapsed_ms: u64,
    /// Prompts eventually answered correctly.
    pub correct_exercises: u32,
    /// Prompts answered correctly on their first submission.
    pub first_try_correct_exercises: u32,
    /// Total prompts in the challenge.
    pub total_exercises: u32,
    /// Whether any hint was used.
    pub assisted: bool,
    /// Final point score.
    pub score: u64,
    /// Wall-clock completion time.
    pub completed_at: TimestampMillis,
}

impl ChallengeResult {
    /// Returns accuracy in basis points, avoiding floating-point persistence.
    pub fn accuracy_basis_points(&self) -> u16 {
        if self.total_exercises == 0 {
            return 0;
        }
        let value = u64::from(self.first_try_correct_exercises.min(self.total_exercises)) * 10_000
            / u64::from(self.total_exercises);
        u16::try_from(value).unwrap_or(10_000)
    }

    /// Returns whether this result may establish a clean best time.
    pub const fn is_clean_record_eligible(&self) -> bool {
        self.completed && !self.assisted && self.total_exercises > 0
    }
}

/// Aggregate records for one curated challenge and learner.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ChallengeRecord {
    /// Owning learner profile.
    pub profile_id: ProfileId,
    /// Curated challenge.
    pub challenge_id: ChallengeId,
    /// Number of started runs reported to this record.
    pub runs: u32,
    /// Number of runs that reached the end.
    pub completions: u32,
    /// Fastest fully correct, unassisted completion.
    pub best_clean_time_ms: Option<u64>,
    /// Highest score from a clean-record-eligible run.
    pub best_clean_score: Option<u64>,
    /// Most recent completion time.
    pub last_completed_at: Option<TimestampMillis>,
}

impl ChallengeRecord {
    /// Creates an empty challenge record.
    pub fn new(profile_id: ProfileId, challenge_id: ChallengeId) -> Self {
        Self {
            profile_id,
            challenge_id,
            runs: 0,
            completions: 0,
            best_clean_time_ms: None,
            best_clean_score: None,
            last_completed_at: None,
        }
    }

    /// Applies a run and returns whether it established a new clean best time.
    pub fn apply_result(&mut self, result: &ChallengeResult) -> bool {
        debug_assert_eq!(self.challenge_id, result.challenge_id);
        self.runs = self.runs.saturating_add(1);
        if result.completed {
            self.completions = self.completions.saturating_add(1);
            self.last_completed_at = Some(result.completed_at);
        }
        if !result.is_clean_record_eligible() {
            return false;
        }

        self.best_clean_score = Some(
            self.best_clean_score
                .map_or(result.score, |score| score.max(result.score)),
        );
        let is_new_best = self
            .best_clean_time_ms
            .is_none_or(|best| result.elapsed_ms < best);
        if is_new_best {
            self.best_clean_time_ms = Some(result.elapsed_ms);
        }
        is_new_best
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn challenge_result(assisted: bool, elapsed_ms: u64) -> ChallengeResult {
        ChallengeResult {
            challenge_id: "challenge.one".into(),
            completed: true,
            elapsed_ms,
            correct_exercises: 10,
            first_try_correct_exercises: 10,
            total_exercises: 10,
            assisted,
            score: 1_000,
            completed_at: TimestampMillis::new(100),
        }
    }

    #[test]
    fn assisted_run_cannot_replace_clean_record() {
        let mut record = ChallengeRecord::new("profile".into(), "challenge.one".into());
        assert!(record.apply_result(&challenge_result(false, 5_000)));
        assert!(!record.apply_result(&challenge_result(true, 1_000)));
        assert_eq!(record.best_clean_time_ms, Some(5_000));
    }

    #[test]
    fn lesson_progress_is_monotonic() {
        let mut progress = LessonProgress::new("profile".into(), "lesson".into(), 1, 3);
        progress.record_steps(2, TimestampMillis::new(10));
        progress.record_steps(1, TimestampMillis::new(20));
        assert_eq!(progress.completed_steps, 2);
        progress.record_steps(3, TimestampMillis::new(30));
        progress.record_steps(3, TimestampMillis::new(40));
        assert_eq!(progress.completed_at, Some(TimestampMillis::new(30)));
    }
}

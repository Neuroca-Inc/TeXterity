//! Deterministic mastery evidence and spaced-review scheduling.

use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::{HintLevel, ProfileId, SkillId, TimestampMillis};

const MINUTE_MS: u64 = 60_000;
const DAY_MS: u64 = 24 * 60 * MINUTE_MS;

/// A stage in the fixed spaced-review schedule.
#[derive(
    Clone, Copy, Debug, Default, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize,
)]
#[repr(u8)]
#[serde(rename_all = "snake_case")]
pub enum ReviewStage {
    /// Review again in the same session.
    #[default]
    SameSession = 0,
    /// Review after ten minutes.
    TenMinutes = 1,
    /// Review after one day.
    OneDay = 2,
    /// Review after three days.
    ThreeDays = 3,
    /// Review after seven days.
    SevenDays = 4,
    /// Review after twenty-one days.
    TwentyOneDays = 5,
    /// Review after sixty days.
    SixtyDays = 6,
}

impl ReviewStage {
    /// Returns the stable numeric representation used by storage adapters.
    pub const fn index(self) -> u8 {
        self as u8
    }

    /// Returns the delay associated with this stage.
    pub const fn delay_ms(self) -> u64 {
        match self {
            Self::SameSession => 0,
            Self::TenMinutes => 10 * MINUTE_MS,
            Self::OneDay => DAY_MS,
            Self::ThreeDays => 3 * DAY_MS,
            Self::SevenDays => 7 * DAY_MS,
            Self::TwentyOneDays => 21 * DAY_MS,
            Self::SixtyDays => 60 * DAY_MS,
        }
    }

    /// Advances by one stage, saturating at sixty days.
    pub const fn advance(self) -> Self {
        match self {
            Self::SameSession => Self::TenMinutes,
            Self::TenMinutes => Self::OneDay,
            Self::OneDay => Self::ThreeDays,
            Self::ThreeDays => Self::SevenDays,
            Self::SevenDays => Self::TwentyOneDays,
            Self::TwentyOneDays | Self::SixtyDays => Self::SixtyDays,
        }
    }

    /// Drops by one stage, saturating at same-session review.
    pub const fn retreat(self) -> Self {
        match self {
            Self::SameSession | Self::TenMinutes => Self::SameSession,
            Self::OneDay => Self::TenMinutes,
            Self::ThreeDays => Self::OneDay,
            Self::SevenDays => Self::ThreeDays,
            Self::TwentyOneDays => Self::SevenDays,
            Self::SixtyDays => Self::TwentyOneDays,
        }
    }
}

impl TryFrom<u8> for ReviewStage {
    type Error = MasteryConfigError;

    fn try_from(value: u8) -> Result<Self, Self::Error> {
        match value {
            0 => Ok(Self::SameSession),
            1 => Ok(Self::TenMinutes),
            2 => Ok(Self::OneDay),
            3 => Ok(Self::ThreeDays),
            4 => Ok(Self::SevenDays),
            5 => Ok(Self::TwentyOneDays),
            6 => Ok(Self::SixtyDays),
            _ => Err(MasteryConfigError::InvalidReviewStage(value)),
        }
    }
}

/// Versioned constants governing mastery evidence and stability.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct MasteryConfig {
    /// Version persisted with derived mastery state.
    pub version: u32,
    /// Evidence blend used after a correct attempt.
    pub correct_alpha: f64,
    /// Evidence blend used after an incorrect attempt.
    pub incorrect_alpha: f64,
    /// Minimum fluency multiplier.
    pub minimum_fluency: f64,
    /// Maximum fluency multiplier.
    pub maximum_fluency: f64,
    /// Minimum attempts required for stability.
    pub stable_attempts: u32,
    /// Minimum independent correct attempts required for stability.
    pub stable_independent_correct: u32,
    /// Minimum mastery score required for stability.
    pub stable_mastery: f64,
    /// Number of recent attempts considered by the stability gate.
    pub recent_window: usize,
    /// Independent correct results required in the recent window.
    pub required_recent_independent: usize,
}

impl Default for MasteryConfig {
    fn default() -> Self {
        Self {
            version: 1,
            correct_alpha: 0.20,
            incorrect_alpha: 0.30,
            minimum_fluency: 0.60,
            maximum_fluency: 1.00,
            stable_attempts: 8,
            stable_independent_correct: 4,
            stable_mastery: 0.80,
            recent_window: 3,
            required_recent_independent: 2,
        }
    }
}

impl MasteryConfig {
    /// Checks that all constants define bounded, meaningful updates.
    pub fn validate(&self) -> Result<(), MasteryConfigError> {
        for (name, value) in [
            ("correct_alpha", self.correct_alpha),
            ("incorrect_alpha", self.incorrect_alpha),
            ("minimum_fluency", self.minimum_fluency),
            ("maximum_fluency", self.maximum_fluency),
            ("stable_mastery", self.stable_mastery),
        ] {
            if !value.is_finite() || !(0.0..=1.0).contains(&value) {
                return Err(MasteryConfigError::OutOfRange(name));
            }
        }
        if self.minimum_fluency > self.maximum_fluency {
            return Err(MasteryConfigError::InvalidFluencyRange);
        }
        if self.recent_window == 0 || self.required_recent_independent > self.recent_window {
            return Err(MasteryConfigError::InvalidRecentWindow);
        }
        Ok(())
    }
}

/// A validation error in versioned mastery constants.
#[derive(Clone, Debug, Error, Eq, PartialEq)]
pub enum MasteryConfigError {
    /// A named fractional constant was outside `[0, 1]` or not finite.
    #[error("mastery constant {0} must be finite and within [0, 1]")]
    OutOfRange(&'static str),
    /// Fluency lower bound exceeded its upper bound.
    #[error("minimum fluency cannot exceed maximum fluency")]
    InvalidFluencyRange,
    /// The recent-attempt window cannot implement its threshold.
    #[error("recent window must be non-zero and contain its required successes")]
    InvalidRecentWindow,
    /// A stored review-stage number was unknown.
    #[error("unknown review stage {0}")]
    InvalidReviewStage(u8),
}

/// Inputs needed to calculate one attempt's mastery evidence.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct AttemptEvidenceInput {
    /// Whether structural grading accepted the answer.
    pub correct: bool,
    /// Strongest assistance used before submission.
    pub hint_level: HintLevel,
    /// Authored expected response time.
    pub target_time_ms: u64,
    /// Active learner response time after excluded intervals are removed.
    pub response_time_ms: u64,
}

/// Fully expanded evidence components for an attempt.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct AttemptEvidence {
    /// `1.0` for a correct answer and `0.0` otherwise.
    pub correctness: f64,
    /// Hint-dependent independence weight.
    pub independence: f64,
    /// Target-to-response-time ratio after clamping.
    pub fluency: f64,
    /// Product of correctness, independence, and fluency.
    pub total: f64,
}

impl AttemptEvidence {
    /// Calculates evidence using a validated configuration.
    pub fn calculate(
        input: AttemptEvidenceInput,
        config: &MasteryConfig,
    ) -> Result<Self, MasteryConfigError> {
        config.validate()?;
        let correctness = f64::from(input.correct);
        let independence = input.hint_level.independence_weight();
        let response_time = input.response_time_ms.max(1) as f64;
        let ratio = input.target_time_ms as f64 / response_time;
        let fluency = ratio.clamp(config.minimum_fluency, config.maximum_fluency);
        Ok(Self {
            correctness,
            independence,
            fluency,
            total: correctness * independence * fluency,
        })
    }
}

/// Persistable mastery and review state for one learner skill.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct SkillProgress {
    /// Owning learner profile.
    pub profile_id: ProfileId,
    /// Skill being tracked.
    pub skill_id: SkillId,
    /// All evaluated attempts.
    pub attempts: u32,
    /// Correct attempts using no hint or only a region name.
    pub independent_correct_attempts: u32,
    /// Correct attempts using stronger assistance.
    pub assisted_correct_attempts: u32,
    /// Incorrect attempts.
    pub incorrect_attempts: u32,
    /// Current exponentially updated score in `[0, 1]`.
    pub mastery: f64,
    /// Most recent practice wall-clock timestamp.
    pub last_practiced_at: Option<TimestampMillis>,
    /// Next scheduled review timestamp.
    pub next_review_at: Option<TimestampMillis>,
    /// Current fixed review stage.
    pub review_stage: ReviewStage,
    /// Outcomes used by the recent independent-production stability gate.
    pub recent_independent_results: Vec<bool>,
}

impl SkillProgress {
    /// Creates empty progress for one profile and skill.
    pub fn new(profile_id: ProfileId, skill_id: SkillId) -> Self {
        Self {
            profile_id,
            skill_id,
            attempts: 0,
            independent_correct_attempts: 0,
            assisted_correct_attempts: 0,
            incorrect_attempts: 0,
            mastery: 0.0,
            last_practiced_at: None,
            next_review_at: None,
            review_stage: ReviewStage::SameSession,
            recent_independent_results: Vec::new(),
        }
    }

    /// Applies one attempt atomically and returns its calculated evidence.
    pub fn apply_attempt(
        &mut self,
        input: AttemptEvidenceInput,
        practiced_at: TimestampMillis,
        config: &MasteryConfig,
    ) -> Result<AttemptEvidence, MasteryConfigError> {
        let evidence = AttemptEvidence::calculate(input, config)?;
        let alpha = if input.correct {
            config.correct_alpha
        } else {
            config.incorrect_alpha
        };

        self.attempts = self.attempts.saturating_add(1);
        if input.correct && input.hint_level.is_independent() {
            self.independent_correct_attempts = self.independent_correct_attempts.saturating_add(1);
        } else if input.correct {
            self.assisted_correct_attempts = self.assisted_correct_attempts.saturating_add(1);
        } else {
            self.incorrect_attempts = self.incorrect_attempts.saturating_add(1);
        }

        self.mastery = (self.mastery + alpha * (evidence.total - self.mastery)).clamp(0.0, 1.0);
        self.last_practiced_at = Some(practiced_at);

        self.review_stage = if !input.correct {
            self.review_stage.retreat()
        } else if input.hint_level == HintLevel::None {
            self.review_stage.advance()
        } else {
            self.review_stage
        };
        self.next_review_at = Some(practiced_at.saturating_add(self.review_stage.delay_ms()));

        self.recent_independent_results
            .push(input.correct && input.hint_level.is_independent());
        if self.recent_independent_results.len() > config.recent_window {
            let excess = self.recent_independent_results.len() - config.recent_window;
            self.recent_independent_results.drain(..excess);
        }

        Ok(evidence)
    }

    /// Returns whether every transparent stability gate is currently met.
    pub fn is_stable(&self, config: &MasteryConfig) -> bool {
        config.validate().is_ok()
            && self.attempts >= config.stable_attempts
            && self.independent_correct_attempts >= config.stable_independent_correct
            && self.mastery >= config.stable_mastery
            && self.recent_independent_results.len() >= config.recent_window
            && self
                .recent_independent_results
                .iter()
                .filter(|result| **result)
                .count()
                >= config.required_recent_independent
    }

    /// Returns whether this skill is due at the supplied wall-clock time.
    pub fn is_due(&self, now: TimestampMillis) -> bool {
        self.next_review_at.is_some_and(|due| due <= now)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(correct: bool, hint_level: HintLevel) -> AttemptEvidenceInput {
        AttemptEvidenceInput {
            correct,
            hint_level,
            target_time_ms: 1_000,
            response_time_ms: 1_000,
        }
    }

    #[test]
    fn evidence_matches_specification_constants() {
        let config = MasteryConfig::default();
        let evidence = AttemptEvidence::calculate(
            AttemptEvidenceInput {
                correct: true,
                hint_level: HintLevel::RegionSyntax,
                target_time_ms: 600,
                response_time_ms: 2_000,
            },
            &config,
        )
        .expect("default configuration is valid");

        assert_eq!(evidence.correctness, 1.0);
        assert_eq!(evidence.independence, 0.65);
        assert_eq!(evidence.fluency, 0.60);
        assert!((evidence.total - 0.39).abs() < f64::EPSILON);
    }

    #[test]
    fn correct_and_incorrect_updates_use_distinct_alphas() {
        let config = MasteryConfig::default();
        let mut progress = SkillProgress::new("profile".into(), "skill".into());
        progress
            .apply_attempt(
                input(true, HintLevel::None),
                TimestampMillis::new(0),
                &config,
            )
            .expect("valid update");
        assert!((progress.mastery - 0.20).abs() < f64::EPSILON);

        progress
            .apply_attempt(
                input(false, HintLevel::None),
                TimestampMillis::new(1),
                &config,
            )
            .expect("valid update");
        assert!((progress.mastery - 0.14).abs() < f64::EPSILON);
    }

    #[test]
    fn only_clean_correct_attempt_advances_review_stage() {
        let config = MasteryConfig::default();
        let now = TimestampMillis::new(5_000);
        let mut progress = SkillProgress::new("profile".into(), "skill".into());

        progress
            .apply_attempt(input(true, HintLevel::RegionNameOnly), now, &config)
            .expect("valid update");
        assert_eq!(progress.review_stage, ReviewStage::SameSession);

        progress
            .apply_attempt(input(true, HintLevel::None), now, &config)
            .expect("valid update");
        assert_eq!(progress.review_stage, ReviewStage::TenMinutes);
        assert_eq!(
            progress.next_review_at,
            Some(now.saturating_add(10 * MINUTE_MS))
        );

        progress
            .apply_attempt(input(false, HintLevel::None), now, &config)
            .expect("valid update");
        assert_eq!(progress.review_stage, ReviewStage::SameSession);
    }

    #[test]
    fn stability_requires_every_gate() {
        let config = MasteryConfig::default();
        let mut progress = SkillProgress::new("profile".into(), "skill".into());
        progress.attempts = 8;
        progress.independent_correct_attempts = 4;
        progress.mastery = 0.80;
        progress.recent_independent_results = vec![true, false, true];
        assert!(progress.is_stable(&config));

        progress.mastery = 0.79;
        assert!(!progress.is_stable(&config));
    }
}

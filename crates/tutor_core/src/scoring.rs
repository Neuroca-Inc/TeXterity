//! Challenge and Endless scoring.

use serde::{Deserialize, Serialize};

use crate::HintLevel;

/// Versioned constants for point scoring.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct ScoringConfig {
    /// Base points for a correct answer.
    pub base_correct: u32,
    /// Multiplier for an answer without hints.
    pub no_hint_multiplier: f64,
    /// Multiplier after a local region hint.
    pub region_hint_multiplier: f64,
    /// Multiplier after a whole guide or filled answer.
    pub whole_guide_multiplier: f64,
    /// Minimum target-time to response-time multiplier.
    pub minimum_speed_multiplier: f64,
    /// Maximum target-time to response-time multiplier.
    pub maximum_speed_multiplier: f64,
    /// Additional multiplier per clean streak item.
    pub streak_step: f64,
    /// Maximum clean streak multiplier.
    pub maximum_streak_multiplier: f64,
}

impl Default for ScoringConfig {
    fn default() -> Self {
        Self {
            base_correct: 100,
            no_hint_multiplier: 1.0,
            region_hint_multiplier: 0.70,
            whole_guide_multiplier: 0.25,
            minimum_speed_multiplier: 0.50,
            maximum_speed_multiplier: 1.50,
            streak_step: 0.02,
            maximum_streak_multiplier: 1.50,
        }
    }
}

impl ScoringConfig {
    fn independence_multiplier(&self, hint_level: HintLevel) -> f64 {
        match hint_level {
            HintLevel::None => self.no_hint_multiplier,
            HintLevel::RegionNameOnly | HintLevel::RegionSyntax => self.region_hint_multiplier,
            HintLevel::WholeGuide | HintLevel::FilledAnswer => self.whole_guide_multiplier,
        }
    }
}

/// Auditable components of a correct-answer score.
#[derive(Clone, Copy, Debug, Deserialize, PartialEq, Serialize)]
pub struct ScoreBreakdown {
    /// Hint-dependent multiplier.
    pub independence_multiplier: f64,
    /// Clamped target-time to response-time multiplier.
    pub speed_multiplier: f64,
    /// Multiplier contributed by the clean streak.
    pub streak_multiplier: f64,
    /// Rounded score delta.
    pub delta: u32,
}

/// Calculates the score for one correct answer.
#[allow(clippy::cast_precision_loss, clippy::cast_possible_truncation)]
pub fn score_correct(
    target_time_ms: u64,
    response_time_ms: u64,
    hint_level: HintLevel,
    clean_streak: u32,
    config: &ScoringConfig,
) -> ScoreBreakdown {
    let independence_multiplier = config.independence_multiplier(hint_level);
    let speed_multiplier = (target_time_ms as f64 / response_time_ms.max(1) as f64).clamp(
        config.minimum_speed_multiplier,
        config.maximum_speed_multiplier,
    );
    let streak_multiplier =
        (1.0 + config.streak_step * f64::from(clean_streak)).min(config.maximum_streak_multiplier);
    let raw = f64::from(config.base_correct)
        * independence_multiplier
        * speed_multiplier
        * streak_multiplier;
    let delta = raw.round().clamp(0.0, f64::from(u32::MAX)) as u32;
    ScoreBreakdown {
        independence_multiplier,
        speed_multiplier,
        streak_multiplier,
        delta,
    }
}

/// Running point and streak state for a scored session.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct ScoreState {
    /// Accumulated points.
    pub total: u64,
    /// Current uninterrupted streak of correct, unassisted answers.
    pub clean_streak: u32,
    /// Longest clean streak reached in this session.
    pub longest_clean_streak: u32,
}

impl ScoreState {
    /// Applies a graded answer and returns its point breakdown when correct.
    pub fn apply_answer(
        &mut self,
        correct: bool,
        target_time_ms: u64,
        response_time_ms: u64,
        hint_level: HintLevel,
        config: &ScoringConfig,
    ) -> Option<ScoreBreakdown> {
        if !correct {
            self.clean_streak = 0;
            return None;
        }

        if hint_level == HintLevel::None {
            self.clean_streak = self.clean_streak.saturating_add(1);
            self.longest_clean_streak = self.longest_clean_streak.max(self.clean_streak);
        } else {
            self.clean_streak = 0;
        }
        let breakdown = score_correct(
            target_time_ms,
            response_time_ms,
            hint_level,
            self.clean_streak,
            config,
        );
        self.total = self.total.saturating_add(u64::from(breakdown.delta));
        Some(breakdown)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn score_formula_matches_specification() {
        let config = ScoringConfig::default();
        let score = score_correct(1_000, 1_000, HintLevel::None, 10, &config);
        assert_eq!(score.independence_multiplier, 1.0);
        assert_eq!(score.speed_multiplier, 1.0);
        assert_eq!(score.streak_multiplier, 1.2);
        assert_eq!(score.delta, 120);
    }

    #[test]
    fn speed_and_streak_are_clamped() {
        let config = ScoringConfig::default();
        let score = score_correct(10_000, 1, HintLevel::None, u32::MAX, &config);
        assert_eq!(score.speed_multiplier, 1.5);
        assert_eq!(score.streak_multiplier, 1.5);
        assert_eq!(score.delta, 225);
    }

    #[test]
    fn assistance_breaks_clean_streak_but_still_scores() {
        let mut state = ScoreState {
            total: 0,
            clean_streak: 4,
            longest_clean_streak: 4,
        };
        let result = state
            .apply_answer(
                true,
                1_000,
                1_000,
                HintLevel::RegionSyntax,
                &ScoringConfig::default(),
            )
            .expect("correct answers score");
        assert_eq!(state.clean_streak, 0);
        assert_eq!(result.delta, 70);
    }

    #[test]
    fn incorrect_answer_resets_streak_without_subtracting_score() {
        let mut state = ScoreState {
            total: 500,
            clean_streak: 3,
            longest_clean_streak: 3,
        };
        assert!(
            state
                .apply_answer(
                    false,
                    1_000,
                    1_000,
                    HintLevel::None,
                    &ScoringConfig::default(),
                )
                .is_none()
        );
        assert_eq!(state.total, 500);
        assert_eq!(state.clean_streak, 0);
    }
}

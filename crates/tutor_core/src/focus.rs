//! Deterministic recommendations for short weak-skill repair sessions.

use std::cmp::Ordering;

use serde::{Deserialize, Serialize};

use crate::{SkillId, SkillProgress, TimestampMillis};

/// Bounds and default length for Focus Practice.
#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct FocusConfig {
    /// Minimum default session length.
    pub minimum_exercises: usize,
    /// Maximum default session length.
    pub maximum_exercises: usize,
    /// Normal session length before content availability is considered.
    pub default_exercises: usize,
    /// Maximum distinct skills included in one short session.
    pub maximum_skills: usize,
}

impl Default for FocusConfig {
    fn default() -> Self {
        Self {
            minimum_exercises: 5,
            maximum_exercises: 15,
            default_exercises: 10,
            maximum_skills: 3,
        }
    }
}

/// Transparent reason that a skill entered Focus Practice.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum FocusReason {
    /// The scheduled review deadline has passed by this many milliseconds.
    Overdue { overdue_ms: u64 },
    /// The skill has one of the lowest mastery scores.
    LowMastery { mastery: f64 },
}

impl FocusReason {
    /// Produces a short learner-facing explanation.
    pub fn explanation(&self) -> String {
        match self {
            Self::Overdue { overdue_ms } => {
                let minutes = overdue_ms / 60_000;
                format!("Scheduled review is overdue by about {minutes} minutes.")
            }
            Self::LowMastery { mastery } => {
                format!(
                    "Current mastery is {:.0}% and needs reinforcement.",
                    mastery * 100.0
                )
            }
        }
    }
}

/// One ranked skill recommendation.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct FocusRecommendation {
    /// Skill to practice.
    pub skill_id: SkillId,
    /// Learner-visible selection reason.
    pub reason: FocusReason,
}

/// Domain plan consumed by the exercise selector and results screen.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
pub struct FocusPlan {
    /// Ranked skills to emphasize.
    pub recommendations: Vec<FocusRecommendation>,
    /// Desired exercise count, constrained to the configured 5–15 range.
    pub target_exercises: usize,
}

/// Ranks overdue skills first, then the lowest mastery scores.
pub fn recommend_focus(
    progress: &[SkillProgress],
    now: TimestampMillis,
    config: FocusConfig,
) -> FocusPlan {
    let minimum = config.minimum_exercises.min(config.maximum_exercises);
    let maximum = config.maximum_exercises.max(minimum);
    let target_exercises = config.default_exercises.clamp(minimum, maximum);
    let mut candidates: Vec<_> = progress
        .iter()
        .map(|skill| {
            let overdue = skill
                .next_review_at
                .filter(|due| *due <= now)
                .map(|due| now.elapsed_since(due));
            (skill, overdue)
        })
        .collect();
    candidates.sort_by(|(left, left_overdue), (right, right_overdue)| {
        match (left_overdue, right_overdue) {
            (Some(left_ms), Some(right_ms)) => right_ms
                .cmp(left_ms)
                .then_with(|| compare_mastery(left.mastery, right.mastery))
                .then_with(|| left.skill_id.cmp(&right.skill_id)),
            (Some(_), None) => Ordering::Less,
            (None, Some(_)) => Ordering::Greater,
            (None, None) => compare_mastery(left.mastery, right.mastery)
                .then_with(|| left.skill_id.cmp(&right.skill_id)),
        }
    });

    let recommendations = candidates
        .into_iter()
        .take(config.maximum_skills)
        .map(|(skill, overdue)| FocusRecommendation {
            skill_id: skill.skill_id.clone(),
            reason: overdue.map_or(
                FocusReason::LowMastery {
                    mastery: skill.mastery,
                },
                |overdue_ms| FocusReason::Overdue { overdue_ms },
            ),
        })
        .collect();

    FocusPlan {
        recommendations,
        target_exercises,
    }
}

fn compare_mastery(left: f64, right: f64) -> Ordering {
    left.partial_cmp(&right).unwrap_or(Ordering::Equal)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{ProfileId, ReviewStage};

    fn progress(id: &str, mastery: f64, due: Option<i64>) -> SkillProgress {
        SkillProgress {
            profile_id: ProfileId::from("profile"),
            skill_id: SkillId::from(id),
            attempts: 1,
            independent_correct_attempts: 0,
            assisted_correct_attempts: 0,
            incorrect_attempts: 1,
            mastery,
            last_practiced_at: None,
            next_review_at: due.map(TimestampMillis::new),
            review_stage: ReviewStage::SameSession,
            recent_independent_results: vec![false],
        }
    }

    #[test]
    fn overdue_skills_precede_merely_weak_skills() {
        let now = TimestampMillis::new(10_000);
        let plan = recommend_focus(
            &[
                progress("weak", 0.1, None),
                progress("due", 0.8, Some(5_000)),
            ],
            now,
            FocusConfig::default(),
        );
        assert_eq!(plan.recommendations[0].skill_id, SkillId::from("due"));
        assert_eq!(plan.target_exercises, 10);
        assert!(matches!(
            plan.recommendations[0].reason,
            FocusReason::Overdue { overdue_ms: 5_000 }
        ));
    }

    #[test]
    fn weak_skills_have_stable_tie_breaking() {
        let plan = recommend_focus(
            &[
                progress("b", 0.2, None),
                progress("a", 0.2, None),
                progress("c", 0.1, None),
            ],
            TimestampMillis::new(0),
            FocusConfig::default(),
        );
        let ids: Vec<_> = plan
            .recommendations
            .iter()
            .map(|item| item.skill_id.as_str())
            .collect();
        assert_eq!(ids, vec!["c", "a", "b"]);
    }
}

//! Data-driven, deterministic achievement evaluation.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::{AchievementId, ProfileId, TimestampMillis};

/// A transparent achievement condition.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case", tag = "kind", content = "target")]
pub enum AchievementRule {
    /// At least this many evaluated exercise attempts.
    Attempts(u32),
    /// At least this many correct independent attempts.
    IndependentCorrect(u32),
    /// At least this many completed lessons.
    LessonsCompleted(u32),
    /// At least this many currently stable skills.
    StableSkills(u32),
    /// Reach this clean-answer streak.
    CleanStreak(u32),
    /// Complete this many fully correct, unassisted challenges.
    CleanChallenges(u32),
}

impl AchievementRule {
    fn progress(&self, metrics: &AchievementMetrics) -> (u32, u32) {
        match *self {
            Self::Attempts(target) => (metrics.attempts, target),
            Self::IndependentCorrect(target) => (metrics.independent_correct, target),
            Self::LessonsCompleted(target) => (metrics.lessons_completed, target),
            Self::StableSkills(target) => (metrics.stable_skills, target),
            Self::CleanStreak(target) => (metrics.longest_clean_streak, target),
            Self::CleanChallenges(target) => (metrics.clean_challenges, target),
        }
    }
}

/// Authored achievement metadata and rule.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct AchievementDefinition {
    /// Stable definition identifier.
    pub id: AchievementId,
    /// Short learner-facing title.
    pub title: String,
    /// Explanation of the rewarded learning milestone.
    pub description: String,
    /// Deterministic unlock condition.
    pub rule: AchievementRule,
}

/// Aggregate metrics supplied to achievement evaluation.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
pub struct AchievementMetrics {
    /// All evaluated exercise attempts.
    pub attempts: u32,
    /// Correct attempts qualifying as independent production.
    pub independent_correct: u32,
    /// Lessons whose completion gate has been reached.
    pub lessons_completed: u32,
    /// Skills currently satisfying every stability gate.
    pub stable_skills: u32,
    /// Longest clean streak across relevant modes.
    pub longest_clean_streak: u32,
    /// Fully correct, unassisted challenge completions.
    pub clean_challenges: u32,
}

/// Persistable proof that one profile unlocked an achievement.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct AchievementRecord {
    /// Owning learner profile.
    pub profile_id: ProfileId,
    /// Unlocked achievement.
    pub achievement_id: AchievementId,
    /// Wall-clock unlock time.
    pub unlocked_at: TimestampMillis,
}

/// Newly unlocked record plus presentation metadata.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct AchievementUnlock {
    /// Record to persist.
    pub record: AchievementRecord,
    /// Title to show immediately.
    pub title: String,
    /// Explanation to show immediately.
    pub description: String,
}

/// Evaluates authored definitions without mutating stored records.
pub fn evaluate_achievements(
    profile_id: &ProfileId,
    definitions: &[AchievementDefinition],
    existing: &[AchievementRecord],
    metrics: AchievementMetrics,
    at: TimestampMillis,
) -> Vec<AchievementUnlock> {
    let existing_ids: BTreeSet<_> = existing
        .iter()
        .filter(|record| record.profile_id == *profile_id)
        .map(|record| &record.achievement_id)
        .collect();
    let mut definitions: Vec<_> = definitions.iter().collect();
    definitions.sort_by(|left, right| left.id.cmp(&right.id));
    definitions
        .into_iter()
        .filter(|definition| !existing_ids.contains(&definition.id))
        .filter(|definition| {
            let (progress, target) = definition.rule.progress(&metrics);
            target > 0 && progress >= target
        })
        .map(|definition| AchievementUnlock {
            record: AchievementRecord {
                profile_id: profile_id.clone(),
                achievement_id: definition.id.clone(),
                unlocked_at: at,
            },
            title: definition.title.clone(),
            description: definition.description.clone(),
        })
        .collect()
}

/// Returns the small built-in milestone catalog.
///
/// Content packs may add definitions; these defaults intentionally reward
/// learning evidence rather than daily-use pressure.
pub fn builtin_achievements() -> Vec<AchievementDefinition> {
    vec![
        definition(
            "achievement.first_attempt",
            "First Steps",
            "Complete your first LaTeX production attempt.",
            AchievementRule::Attempts(1),
        ),
        definition(
            "achievement.independent_ten",
            "On Your Own",
            "Produce ten correct answers independently.",
            AchievementRule::IndependentCorrect(10),
        ),
        definition(
            "achievement.lesson_one",
            "Lesson Learned",
            "Complete a lesson.",
            AchievementRule::LessonsCompleted(1),
        ),
        definition(
            "achievement.stable_one",
            "Durable Syntax",
            "Make a skill stable through independent practice.",
            AchievementRule::StableSkills(1),
        ),
        definition(
            "achievement.clean_streak_ten",
            "Clean Run",
            "Reach a clean streak of ten answers.",
            AchievementRule::CleanStreak(10),
        ),
        definition(
            "achievement.clean_challenge_one",
            "Unassisted Challenge",
            "Complete a challenge correctly without hints.",
            AchievementRule::CleanChallenges(1),
        ),
    ]
}

fn definition(
    id: &str,
    title: &str,
    description: &str,
    rule: AchievementRule,
) -> AchievementDefinition {
    AchievementDefinition {
        id: id.into(),
        title: title.into(),
        description: description.into(),
        rule,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn evaluation_is_sorted_and_does_not_unlock_twice() {
        let profile = ProfileId::from("profile");
        let definitions = builtin_achievements();
        let existing = vec![AchievementRecord {
            profile_id: profile.clone(),
            achievement_id: "achievement.first_attempt".into(),
            unlocked_at: TimestampMillis::new(1),
        }];
        let unlocked = evaluate_achievements(
            &profile,
            &definitions,
            &existing,
            AchievementMetrics {
                attempts: 20,
                independent_correct: 10,
                lessons_completed: 0,
                stable_skills: 0,
                longest_clean_streak: 10,
                clean_challenges: 0,
            },
            TimestampMillis::new(2),
        );
        let ids: Vec<_> = unlocked
            .iter()
            .map(|item| item.record.achievement_id.as_str())
            .collect();
        assert_eq!(
            ids,
            vec![
                "achievement.clean_streak_ten",
                "achievement.independent_ten"
            ]
        );
    }
}

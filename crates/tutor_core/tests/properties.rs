use std::collections::BTreeSet;

use proptest::prelude::*;
use tutor_core::{
    AttemptEvidenceInput, ExerciseCandidate, HintLevel, MasteryConfig, ScoreState, ScoringConfig,
    SeededRng, SelectionFactors, SelectionState, Selector, SkillProgress, TimestampMillis,
};

fn hint_from(value: u8) -> HintLevel {
    match value % 5 {
        0 => HintLevel::None,
        1 => HintLevel::RegionNameOnly,
        2 => HintLevel::RegionSyntax,
        3 => HintLevel::WholeGuide,
        _ => HintLevel::FilledAnswer,
    }
}

fn pool() -> Vec<ExerciseCandidate> {
    (0..9)
        .map(|index| ExerciseCandidate {
            exercise_id: format!("exercise.{index}").into(),
            skill_ids: vec![format!("skill.{}", index % 3).into()],
            prerequisite_skill_ids: Vec::new(),
            is_new: false,
            difficulty: 5,
            factors: SelectionFactors::default(),
        })
        .collect()
}

proptest! {
    #[test]
    fn mastery_is_always_finite_and_bounded(
        attempts in prop::collection::vec((any::<bool>(), 0_u8..5, 0_u64..100_000, 0_u64..100_000), 0..200)
    ) {
        let config = MasteryConfig::default();
        let mut progress = SkillProgress::new("profile".into(), "skill".into());
        for (correct, hint, target, response) in attempts {
            progress.apply_attempt(
                AttemptEvidenceInput {
                    correct,
                    hint_level: hint_from(hint),
                    target_time_ms: target,
                    response_time_ms: response,
                },
                TimestampMillis::new(0),
                &config,
            ).expect("default mastery configuration is valid");
            prop_assert!(progress.mastery.is_finite());
            prop_assert!((0.0..=1.0).contains(&progress.mastery));
            prop_assert!(progress.recent_independent_results.len() <= config.recent_window);
        }
    }

    #[test]
    fn scoring_never_subtracts_and_streaks_stay_consistent(
        attempts in prop::collection::vec((any::<bool>(), 0_u8..5, 0_u64..100_000, 0_u64..100_000), 0..200)
    ) {
        let mut state = ScoreState::default();
        let config = ScoringConfig::default();
        let mut previous_total = 0;
        for (correct, hint, target, response) in attempts {
            let hint = hint_from(hint);
            state.apply_answer(correct, target, response, hint, &config);
            prop_assert!(state.total >= previous_total);
            prop_assert!(state.longest_clean_streak >= state.clean_streak);
            if !correct || hint != HintLevel::None {
                prop_assert_eq!(state.clean_streak, 0);
            }
            previous_total = state.total;
        }
    }

    #[test]
    fn any_seed_is_reproducible_and_obeys_five_item_anti_repeat(seed in any::<u64>()) {
        let selector = Selector::default();
        let unlocked = BTreeSet::new();
        let generate = |seed| {
            let mut random = SeededRng::new(seed);
            let mut state = SelectionState::new(60).expect("valid length");
            (0..60).map(|_| {
                selector.select_next(&mut random, &pool(), &unlocked, &mut state)
                    .expect("valid pool")
                    .expect("balanced pool")
                    .exercise_id
            }).collect::<Vec<_>>()
        };
        let first = generate(seed);
        let second = generate(seed);
        prop_assert_eq!(&first, &second);
        for window in first.windows(6) {
            prop_assert!(!window[..5].contains(&window[5]));
        }
    }

    #[test]
    fn timestamp_addition_never_wraps(value in any::<i64>(), duration in any::<u64>()) {
        let start = TimestampMillis::new(value);
        let end = start.saturating_add(duration);
        prop_assert!(end >= start);
    }
}

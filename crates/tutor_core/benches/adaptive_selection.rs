#![forbid(unsafe_code)]

use std::collections::BTreeSet;
use std::hint::black_box;
use std::time::{Duration, Instant};

use tutor_core::{
    ExerciseCandidate, ExerciseId, SeededRng, SelectionFactors, SelectionState, Selector, SkillId,
};

fn main() {
    let skills: Vec<_> = (0..10)
        .map(|index| SkillId::from(format!("benchmark.skill.{index}")))
        .collect();
    let unlocked: BTreeSet<_> = skills.iter().cloned().collect();
    let candidates: Vec<_> = (0..100)
        .map(|index| ExerciseCandidate {
            exercise_id: ExerciseId::from(format!("benchmark.exercise.{index:03}")),
            skill_ids: vec![skills[index % skills.len()].clone()],
            prerequisite_skill_ids: Vec::new(),
            is_new: false,
            difficulty: u8::try_from(index % 10 + 1).unwrap_or(1),
            factors: SelectionFactors {
                due: 1.0 + f64::from(u32::try_from(index % 5).unwrap_or(0)) / 10.0,
                weakness: 1.0,
                lesson_relevance: 1.0,
                difficulty_fit: 1.0,
                novelty: 1.0,
            },
        })
        .collect();
    let selector = Selector::default();
    let mut state = SelectionState::new(10_000).expect("benchmark horizon is valid");
    let mut random = SeededRng::new(0x5445_5874_6572_6974);

    let started = Instant::now();
    for _ in 0..10_000 {
        let selected = selector
            .select_next(&mut random, &candidates, &unlocked, &mut state)
            .expect("benchmark candidates satisfy selector invariants")
            .expect("benchmark pool remains eligible");
        black_box(selected);
    }
    let elapsed = started.elapsed();
    println!("adaptive selection over 10,000 simulated attempts: {elapsed:?}");
    assert!(
        elapsed < Duration::from_secs(2),
        "10,000 adaptive selections exceeded the 2 s regression budget"
    );
}

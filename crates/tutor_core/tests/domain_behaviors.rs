use std::collections::BTreeSet;

use tutor_core::{
    AppAction, AppEffect, AppModel, CoreError, DiagnosticCategory, EndlessVariant,
    ExerciseCandidate, GradeOutcome, HintLevel, Mode, SeededRng, SelectionFactors, SelectionState,
    Selector, SessionExercise, SessionPhase, SessionPlan, SkillId, TimestampMillis, reduce,
};

fn exercise(id: &str) -> SessionExercise {
    SessionExercise {
        exercise_id: id.into(),
        skill_ids: vec!["skill.superscript".into()],
        target_time_ms: 1_000,
    }
}

fn plan(mode: Mode, count: usize) -> SessionPlan {
    SessionPlan {
        session_id: "session".into(),
        profile_id: "profile".into(),
        mode,
        lesson_id: Some("lesson".into()),
        challenge_id: (mode == Mode::Challenge).then(|| "challenge".into()),
        content_version: 1,
        started_at: TimestampMillis::new(10),
        exercises: (0..count)
            .map(|index| exercise(&format!("exercise.{index}")))
            .collect(),
        endless_variant: EndlessVariant::Practice,
        endless_error_limit: None,
    }
}

fn start(mode: Mode, count: usize) -> AppModel {
    let mut model = AppModel::default();
    reduce(&mut model, AppAction::StartSession(plan(mode, count))).expect("valid session");
    model
}

fn submit_and_grade(
    model: &mut AppModel,
    correct: bool,
    auto_advance: bool,
    attempt: &str,
) -> Vec<AppEffect> {
    reduce(model, AppAction::AnswerChanged("x^2".into())).expect("editable");
    reduce(
        model,
        AppAction::SubmitAnswer {
            response_ms: 1_000,
            advance_when_correct: auto_advance,
        },
    )
    .expect("submittable");
    reduce(
        model,
        AppAction::AnswerEvaluated {
            outcome: GradeOutcome {
                attempt_id: attempt.into(),
                correct,
                diagnostic_category: (!correct).then_some(DiagnosticCategory::WrongConstruct),
            },
            evaluated_at: TimestampMillis::new(20),
        },
    )
    .expect("grade applies")
}

#[test]
fn reducer_runs_complete_lifecycle_and_emits_storage_effects() {
    let mut model = start(Mode::Learning, 2);
    assert_eq!(
        model.session.as_ref().map(|item| item.phase),
        Some(SessionPhase::PromptShown)
    );
    let effects = submit_and_grade(&mut model, true, false, "attempt.1");
    assert!(matches!(effects[0], AppEffect::PersistAttempt(_)));
    assert!(matches!(effects[1], AppEffect::ApplySkillEvidence { .. }));
    assert_eq!(
        model.session.as_ref().map(|item| item.phase),
        Some(SessionPhase::FeedbackShown)
    );
    reduce(
        &mut model,
        AppAction::AdvanceExercise {
            prompt_started_at: TimestampMillis::new(30),
        },
    )
    .expect("advance");
    assert_eq!(
        model.session.as_ref().map(|item| item.current_index),
        Some(1)
    );
}

#[test]
fn reducer_errors_leave_model_unchanged() {
    let mut model = start(Mode::Learning, 1);
    let before = model.clone();
    let error = reduce(
        &mut model,
        AppAction::AdvanceExercise {
            prompt_started_at: TimestampMillis::new(30),
        },
    )
    .expect_err("cannot advance before correct feedback");
    assert!(matches!(error, CoreError::InvalidTransition { .. }));
    assert_eq!(model, before);
}

#[test]
fn strongest_hint_persists_and_disqualifies_clean_challenge_time() {
    let mut model = start(Mode::Challenge, 1);
    reduce(&mut model, AppAction::RevealRegionName).expect("hint");
    reduce(&mut model, AppAction::RevealWholeGuide).expect("hint");
    let effects = submit_and_grade(&mut model, true, true, "attempt.1");
    let attempt = effects.iter().find_map(|effect| match effect {
        AppEffect::PersistAttempt(record) => Some(record),
        _ => None,
    });
    assert_eq!(
        attempt.map(|item| item.hint_level),
        Some(HintLevel::WholeGuide)
    );
    let challenge = effects.iter().find_map(|effect| match effect {
        AppEffect::ChallengeCompleted(result) => Some(result),
        _ => None,
    });
    assert!(challenge.is_some_and(|result| result.assisted));
    assert!(challenge.is_some_and(|result| !result.is_clean_record_eligible()));
}

#[test]
fn clean_endless_rejects_hints_transactionally() {
    let mut endless = plan(Mode::Endless, 1);
    endless.endless_variant = EndlessVariant::Clean;
    let mut model = AppModel::default();
    reduce(&mut model, AppAction::StartSession(endless)).expect("valid session");
    let before = model.clone();
    assert_eq!(
        reduce(&mut model, AppAction::RevealRegionSyntax),
        Err(CoreError::HintsDisabled)
    );
    assert_eq!(model, before);
}

#[test]
fn endless_requests_more_buffer_and_stops_at_error_limit() {
    let mut model = start(Mode::Endless, 1);
    let effects = submit_and_grade(&mut model, true, true, "attempt.1");
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, AppEffect::RequestMoreExercises { .. }))
    );

    let mut limited = plan(Mode::Endless, 2);
    limited.endless_error_limit = Some(1);
    let mut model = AppModel::default();
    reduce(&mut model, AppAction::StartSession(limited)).expect("valid session");
    let effects = submit_and_grade(&mut model, false, false, "attempt.2");
    assert!(
        effects
            .iter()
            .any(|effect| matches!(effect, AppEffect::SessionCompleted(_)))
    );
    assert_eq!(
        model.session.as_ref().map(|item| item.phase),
        Some(SessionPhase::Completed)
    );
}

#[test]
fn pause_restores_editing_and_fill_answer_is_tutorial_only() {
    let mut model = start(Mode::Learning, 1);
    reduce(&mut model, AppAction::AnswerChanged("x".into())).expect("edit");
    reduce(&mut model, AppAction::PauseSession).expect("pause");
    reduce(&mut model, AppAction::ResumeSession).expect("resume");
    assert_eq!(
        model.session.as_ref().map(|item| item.phase),
        Some(SessionPhase::AnswerEditing)
    );
    assert_eq!(
        reduce(&mut model, AppAction::FillAnswer("x^{2}".into())),
        Err(CoreError::FillAnswerOutsideTutorial)
    );

    let mut tutorial = start(Mode::Tutorial, 1);
    let effects =
        reduce(&mut tutorial, AppAction::FillAnswer("x^{2}".into())).expect("tutorial fill");
    assert!(matches!(
        effects.as_slice(),
        [AppEffect::HintUsed {
            level: HintLevel::FilledAnswer,
            ..
        }]
    ));
}

fn candidates(count: usize) -> Vec<ExerciseCandidate> {
    (0..count)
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

#[test]
fn fixed_seed_selection_repeats_exactly() {
    let pool = candidates(12);
    let selector = Selector::default();
    let unlocked = BTreeSet::new();
    let generate = || {
        let mut rng = SeededRng::new(42);
        let mut state = SelectionState::new(100).expect("valid length");
        (0..100)
            .map(|_| {
                selector
                    .select_next(&mut rng, &pool, &unlocked, &mut state)
                    .expect("valid candidates")
                    .expect("balanced pool remains")
                    .exercise_id
            })
            .collect::<Vec<_>>()
    };
    assert_eq!(generate(), generate());
}

#[test]
fn six_item_pool_has_five_item_anti_repeat() {
    let pool = candidates(6);
    let selector = Selector::default();
    let unlocked = BTreeSet::new();
    let mut rng = SeededRng::new(7);
    let mut state = SelectionState::new(30).expect("valid length");
    let mut sequence = Vec::new();
    for _ in 0..30 {
        let chosen = selector
            .select_next(&mut rng, &pool, &unlocked, &mut state)
            .expect("valid selection")
            .expect("pool remains");
        assert!(
            !sequence
                .iter()
                .rev()
                .take(5)
                .any(|id| id == &chosen.exercise_id)
        );
        sequence.push(chosen.exercise_id);
    }
}

#[test]
fn selection_enforces_skill_novelty_prerequisite_and_failure_constraints() {
    let mut pool = candidates(12);
    for candidate in pool.iter_mut().take(6) {
        candidate.is_new = true;
    }
    pool[0].prerequisite_skill_ids = vec!["locked".into()];
    let selector = Selector::default();
    let unlocked = BTreeSet::new();
    let mut rng = SeededRng::new(19);
    let mut state = SelectionState::new(100).expect("valid length");
    let mut new_count = 0;
    let mut first = None;
    for index in 0..100 {
        let chosen = selector
            .select_next(&mut rng, &pool, &unlocked, &mut state)
            .expect("valid selection")
            .expect("balanced pool remains");
        assert_ne!(chosen.exercise_id, pool[0].exercise_id);
        if index == 0 {
            state.record_failure(chosen.exercise_id.clone());
            first = Some(chosen.exercise_id.clone());
        } else if index <= 2 {
            assert_ne!(Some(&chosen.exercise_id), first.as_ref());
        }
        new_count += usize::from(chosen.is_new);
    }
    assert!(new_count <= 30);
    for skill in ["skill.0", "skill.1", "skill.2"] {
        assert!(state.skill_count(&SkillId::from(skill)) <= 40);
    }
}

#[test]
fn continuing_selection_extends_cumulative_mix_quotas() {
    let mut pool = candidates(60);
    for candidate in pool.iter_mut().take(24) {
        candidate.is_new = true;
    }
    let selector = Selector::default();
    let unlocked = BTreeSet::new();
    let mut rng = SeededRng::new(91);
    let mut state = SelectionState::new(16).expect("first endless buffer");
    let mut selected_new = 0;
    for _ in 0..16 {
        let chosen = selector
            .select_next(&mut rng, &pool, &unlocked, &mut state)
            .expect("selection")
            .expect("candidate");
        selected_new += usize::from(chosen.is_new);
    }
    assert!(selected_new <= 4);
    for skill in ["skill.0", "skill.1", "skill.2"] {
        assert!(state.skill_count(&SkillId::from(skill)) <= 6);
    }

    state
        .extend_planned_length(32)
        .expect("second endless buffer");
    for _ in 0..16 {
        let chosen = selector
            .select_next(&mut rng, &pool, &unlocked, &mut state)
            .expect("selection")
            .expect("candidate");
        selected_new += usize::from(chosen.is_new);
    }
    assert!(selected_new <= 9);
    for skill in ["skill.0", "skill.1", "skill.2"] {
        assert!(state.skill_count(&SkillId::from(skill)) <= 12);
    }
}

#[test]
fn cold_start_relaxes_only_unavoidable_mix_caps() {
    let mut pool = candidates(20);
    for candidate in &mut pool {
        candidate.is_new = true;
        candidate.skill_ids = vec!["only.skill".into()];
    }
    let selector = Selector::default();
    let mut rng = SeededRng::new(17);
    let mut state = SelectionState::new(16).expect("buffer");
    for _ in 0..16 {
        assert!(
            selector
                .select_next(&mut rng, &pool, &BTreeSet::new(), &mut state)
                .expect("selection")
                .is_some()
        );
    }
}

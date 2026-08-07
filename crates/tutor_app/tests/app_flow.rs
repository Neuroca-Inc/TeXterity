use std::time::Duration;

use egui::Pos2;
use tempfile::tempdir;
use tutor_app::{Feedback, FormulaInteraction, TutorRuntime, TutorialStage};
use tutor_core::{EndlessVariant, Mode};

const LESSON: &str = "foundation.superscript";

#[test]
fn vertical_slice_grades_structurally_and_localizes_wrong_script() {
    let mut runtime = TutorRuntime::ephemeral().expect("runtime");
    runtime
        .start_lesson(LESSON.into(), Mode::Learning)
        .expect("learning session");
    runtime.answer_changed("x^2".to_owned()).expect("answer");
    runtime
        .submit_with_response_ms(800, false)
        .expect("structural grade");
    assert!(matches!(runtime.feedback(), Some(Feedback::Correct { .. })));
    assert_eq!(runtime.summary().attempts, 1);

    let mut wrong = TutorRuntime::ephemeral().expect("second runtime");
    wrong
        .start_lesson(LESSON.into(), Mode::Learning)
        .expect("learning session");
    wrong.answer_changed("x_2".to_owned()).expect("answer");
    wrong
        .submit_with_response_ms(800, false)
        .expect("diagnostic grade");
    assert!(matches!(
        wrong.feedback(),
        Some(Feedback::Incorrect { message, .. }) if message.contains("superscript")
    ));
}

#[test]
fn exponent_hover_and_keyboard_navigation_reveal_exact_authored_source() {
    let mut runtime = TutorRuntime::ephemeral().expect("runtime");
    runtime
        .start_lesson(LESSON.into(), Mode::Learning)
        .expect("learning session");
    let formula = runtime.formula().expect("prepared formula");
    let exponent = formula
        .layout
        .hit_regions
        .iter()
        .find(|region| region.metadata.tooltip.original_fragment == "^{2}")
        .expect("exact exponent region");
    let local = Pos2::new(
        (exponent.bounds.min_x + exponent.bounds.max_x) / 2.0,
        (exponent.bounds.min_y + exponent.bounds.max_y) / 2.0,
    );
    let font_size = 48.0;
    let point = Pos2::new(local.x * font_size, local.y * font_size);
    let direct = formula
        .layout
        .hit_test_points(point, Pos2::ZERO, font_size, false)
        .expect("direct hit");
    assert_eq!(
        direct.node_id,
        exponent.node_id,
        "direct fragment: {} regions: {:?}",
        direct.metadata.tooltip.original_fragment,
        formula
            .layout
            .hit_regions
            .iter()
            .filter(|region| region.contains_em(local))
            .map(|region| (
                region.node_id,
                region.metadata.tooltip.original_fragment.as_str(),
                region.bounds.area(),
                region.pedagogical_priority,
            ))
            .collect::<Vec<_>>()
    );
    let mut interaction = FormulaInteraction::default();
    let selected = interaction.update_pointer(
        &formula.layout,
        Some(point),
        Pos2::ZERO,
        font_size,
        false,
        Duration::ZERO,
    );
    assert_eq!(selected, Some(exponent.node_id));
    assert_eq!(formula.fragment(exponent.node_id), Some("^{2}"));

    let enclosing = formula
        .layout
        .hit_test_points(point, Pos2::ZERO, font_size, true)
        .expect("shift parent");
    assert_ne!(enclosing.node_id, exponent.node_id);

    let mut keyboard = FormulaInteraction::default();
    let mut found = false;
    for _ in 0..formula.layout.keyboard_regions.len() {
        keyboard.navigate(&formula.layout, 1);
        found |= keyboard
            .selected(&formula.layout)
            .is_some_and(|region| region.metadata.tooltip.original_fragment == "^{2}");
    }
    assert!(
        found,
        "keyboard traversal reaches the exact exponent region"
    );
}

#[test]
fn attempt_mastery_and_lesson_completion_survive_restart() {
    let directory = tempdir().expect("temporary data directory");
    let mastery_before = {
        let mut runtime = TutorRuntime::open_in_directory(directory.path()).expect("runtime");
        runtime
            .start_lesson(LESSON.into(), Mode::Learning)
            .expect("learning session");
        while runtime.model().route
            == tutor_core::AppRoute::Session(
                runtime
                    .model()
                    .session
                    .as_ref()
                    .expect("active session")
                    .plan
                    .session_id
                    .clone(),
            )
        {
            let answer = runtime
                .current_exercise()
                .expect("current exercise")
                .canonical_latex
                .clone();
            runtime.answer_changed(answer).expect("answer");
            runtime
                .submit_with_response_ms(900, true)
                .expect("complete and persist");
        }
        let attempts = runtime.summary().attempts;
        assert!(attempts >= 1);
        assert_eq!(runtime.summary().completed_lessons, 1);
        let skill_id = runtime
            .skills()
            .keys()
            .find(|id| id.as_str().contains("superscript"))
            .expect("superscript skill")
            .clone();
        (
            attempts,
            skill_id.clone(),
            runtime.skills().get(&skill_id).expect("mastery").mastery,
        )
    };

    let reopened = TutorRuntime::open_in_directory(directory.path()).expect("reopened runtime");
    assert_eq!(reopened.summary().attempts, mastery_before.0);
    assert_eq!(reopened.summary().completed_lessons, 1);
    let restored = reopened
        .skills()
        .get(&mastery_before.1)
        .expect("restored mastery")
        .mastery;
    assert!((restored - mastery_before.2).abs() < 1.0e-12);
    assert!(
        reopened
            .lessons()
            .get(&LESSON.into())
            .is_some_and(|progress| progress.completed)
    );
}

#[test]
fn whole_guide_records_assistance_without_inserting_source() {
    let mut runtime = TutorRuntime::ephemeral().expect("runtime");
    runtime
        .start_lesson(LESSON.into(), Mode::Learning)
        .expect("learning session");
    runtime
        .answer_changed("partial".to_owned())
        .expect("answer");
    runtime.toggle_guide().expect("guide");
    assert_eq!(
        runtime
            .model()
            .session
            .as_ref()
            .map(|session| session.answer.as_str()),
        Some("partial")
    );
    assert!(
        runtime
            .model()
            .session
            .as_ref()
            .is_some_and(|session| { session.strongest_hint == tutor_core::HintLevel::WholeGuide })
    );
}

#[test]
fn every_required_mode_builds_a_real_session_plan() {
    for mode in [Mode::Tutorial, Mode::Learning] {
        let mut runtime = TutorRuntime::ephemeral().expect("runtime");
        runtime
            .start_lesson(LESSON.into(), mode)
            .expect("lesson mode");
        assert_eq!(
            runtime
                .model()
                .session
                .as_ref()
                .map(|session| session.plan.mode),
            Some(mode)
        );
        assert!(runtime.formula().is_some());
    }

    let mut challenge = TutorRuntime::ephemeral().expect("challenge runtime");
    let challenge_id = challenge
        .catalog()
        .challenges()
        .first()
        .expect("built-in challenge")
        .id
        .clone();
    challenge.start_challenge(challenge_id).expect("challenge");
    assert_eq!(
        challenge
            .model()
            .session
            .as_ref()
            .map(|session| session.plan.mode),
        Some(Mode::Challenge)
    );

    let mut endless = TutorRuntime::ephemeral().expect("endless runtime");
    endless
        .start_endless(42, EndlessVariant::Clean)
        .expect("endless");
    assert!(endless.model().session.as_ref().is_some_and(|session| {
        session.plan.mode == Mode::Endless
            && session.plan.endless_variant == EndlessVariant::Clean
            && !session.plan.exercises.is_empty()
    }));

    let mut focus = TutorRuntime::ephemeral().expect("focus runtime");
    focus.start_focus().expect("focus");
    assert!(focus.model().session.as_ref().is_some_and(|session| {
        session.plan.mode == Mode::FocusPractice && (5..=15).contains(&session.plan.exercises.len())
    }));
}

#[test]
fn tutorial_requires_the_guided_prelude_before_production_input() {
    let mut runtime = TutorRuntime::ephemeral().expect("runtime");
    runtime
        .start_lesson(LESSON.into(), Mode::Tutorial)
        .expect("tutorial session");
    assert_eq!(
        runtime.tutorial_state().map(|state| state.stage),
        Some(TutorialStage::Explain)
    );
    assert!(runtime.answer_changed("x^2".to_owned()).is_err());
    assert!(runtime.submit_with_response_ms(1, false).is_err());

    runtime.advance_tutorial_prelude().expect("demonstration");
    assert_eq!(
        runtime.tutorial_state().map(|state| state.stage),
        Some(TutorialStage::Demonstrate)
    );
    runtime
        .advance_tutorial_prelude()
        .expect("fragment exercise");
    runtime
        .tutorial_fragment_changed("x_2".to_owned())
        .expect("fragment input");
    assert!(
        !runtime
            .submit_tutorial_fragment()
            .expect("incorrect fragment is handled")
    );
    assert_eq!(
        runtime.tutorial_state().map(|state| state.stage),
        Some(TutorialStage::CompleteFragment)
    );
    runtime
        .tutorial_fragment_changed("^{2}".to_owned())
        .expect("correct fragment input");
    assert!(
        runtime
            .submit_tutorial_fragment()
            .expect("correct fragment")
    );
    assert_eq!(
        runtime.tutorial_state().map(|state| state.stage),
        Some(TutorialStage::Production)
    );
    runtime
        .answer_changed("x^2".to_owned())
        .expect("production input");
}

#[test]
fn bounded_quantum_macro_profile_renders_original_and_expanded_source() {
    let mut runtime = TutorRuntime::ephemeral().expect("runtime");
    runtime
        .start_lesson("advanced-physics.quantum-states".into(), Mode::Learning)
        .expect("quantum lesson");
    let exercise = runtime.current_exercise().expect("macro exercise");
    assert_eq!(exercise.notation_profile, "physics.quantum");
    assert!(exercise.canonical_latex.contains(r"\bra"));
    let formula = runtime.formula().expect("profile-aware formula");
    assert!(formula.layout.source.contains(r"\bra"));
    assert!(formula.layout.expanded_source.contains(r"\left\langle"));
    assert!(formula.layout.hit_regions.iter().any(|region| {
        region.metadata.tooltip.original_fragment.contains(r"\bra")
            && region.metadata.tooltip.expanded_fragment.is_some()
    }));
}

#[test]
fn challenge_hint_opt_in_is_reset_for_each_new_run() {
    let mut runtime = TutorRuntime::ephemeral().expect("runtime");
    let first = runtime.catalog().challenges()[0].id.clone();
    let second = runtime.catalog().challenges()[1].id.clone();
    runtime.start_challenge(first).expect("first challenge");
    runtime.enable_challenge_hints();
    assert!(runtime.challenge_hints_enabled());
    runtime.abandon_session().expect("abandon first run");
    runtime.start_challenge(second).expect("second challenge");
    assert!(!runtime.challenge_hints_enabled());
}

#[test]
fn clean_challenge_achievement_unlocks_on_the_completing_attempt() {
    let mut runtime = TutorRuntime::ephemeral().expect("runtime");
    let challenge_id = runtime.catalog().challenges()[0].id.clone();
    runtime
        .start_challenge(challenge_id.clone())
        .expect("challenge");
    while matches!(runtime.model().route, tutor_core::AppRoute::Session(_)) {
        let answer = runtime
            .current_exercise()
            .expect("current challenge exercise")
            .canonical_latex
            .clone();
        runtime.answer_changed(answer).expect("answer");
        runtime
            .submit_with_response_ms(500, true)
            .expect("complete challenge prompt");
    }
    assert!(
        runtime
            .achievements()
            .iter()
            .any(|record| { record.achievement_id.as_str() == "achievement.clean_challenge_one" })
    );
}

#[test]
fn authored_endless_pool_limits_the_deterministic_plan() {
    let mut runtime = TutorRuntime::ephemeral().expect("runtime");
    runtime
        .start_endless_in_pool(73, EndlessVariant::Practice, "foundation")
        .expect("foundation pool");
    assert_eq!(runtime.endless_pool_id(), Some("foundation"));
    let pool_ids = runtime
        .catalog()
        .pools()
        .iter()
        .find(|pool| pool.id == "foundation")
        .expect("pool")
        .exercise_ids
        .iter()
        .collect::<std::collections::BTreeSet<_>>();
    let session = runtime.model().session.as_ref().expect("session");
    assert!(
        session
            .plan
            .exercises
            .iter()
            .all(|exercise| pool_ids.contains(&exercise.exercise_id))
    );
}

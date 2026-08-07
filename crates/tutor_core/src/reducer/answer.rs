//! Answer, grading, and hint transitions.

use crate::{
    AttemptEvidenceInput, AttemptRecord, HintLevel, Mode, PendingSubmission, ScoringConfig,
    SessionPhase, TimestampMillis,
};

use super::lifecycle::{advance_after_feedback, complete_session, require_phase, session_mut};
use super::{AppEffect, AppModel, CoreError, GradeOutcome};

pub(super) fn change_answer(
    model: &mut AppModel,
    answer: String,
    action: &'static str,
) -> Result<Vec<AppEffect>, CoreError> {
    let session = session_mut(model, action)?;
    require_phase(
        session,
        action,
        &[
            SessionPhase::PromptShown,
            SessionPhase::AnswerEditing,
            SessionPhase::Incorrect,
        ],
    )?;
    session.answer = answer;
    session.phase = SessionPhase::AnswerEditing;
    Ok(Vec::new())
}

pub(super) fn submit_answer(
    model: &mut AppModel,
    response_ms: u64,
    advance_when_correct: bool,
    action: &'static str,
) -> Result<Vec<AppEffect>, CoreError> {
    let session = session_mut(model, action)?;
    require_phase(
        session,
        action,
        &[
            SessionPhase::PromptShown,
            SessionPhase::AnswerEditing,
            SessionPhase::Incorrect,
        ],
    )?;
    let exercise_id = session
        .current_exercise()
        .ok_or(CoreError::InvalidSessionInvariant(
            "current exercise missing",
        ))?
        .exercise_id
        .clone();
    let pending = PendingSubmission {
        answer: session.answer.clone(),
        response_ms,
        advance_when_correct,
    };
    let effect = AppEffect::GradeAnswer {
        session_id: session.plan.session_id.clone(),
        exercise_id,
        answer: pending.answer.clone(),
    };
    session.pending_submission = Some(pending);
    session.phase = SessionPhase::Submitted;
    Ok(vec![effect])
}

pub(super) fn apply_grade(
    model: &mut AppModel,
    outcome: GradeOutcome,
    evaluated_at: TimestampMillis,
    action: &'static str,
) -> Result<Vec<AppEffect>, CoreError> {
    let (mut effects, auto_advance, finish_for_errors) =
        grade_active_submission(model, outcome, evaluated_at, action)?;
    if finish_for_errors {
        effects.extend(complete_session(model, evaluated_at)?);
    } else if auto_advance {
        effects.extend(advance_after_feedback(model, evaluated_at, action)?);
    }
    Ok(effects)
}

fn grade_active_submission(
    model: &mut AppModel,
    outcome: GradeOutcome,
    evaluated_at: TimestampMillis,
    action: &'static str,
) -> Result<(Vec<AppEffect>, bool, bool), CoreError> {
    let session = session_mut(model, action)?;
    require_phase(session, action, &[SessionPhase::Submitted])?;
    let pending = session
        .pending_submission
        .take()
        .ok_or(CoreError::InvalidSessionInvariant(
            "pending submission missing",
        ))?;
    let exercise = session
        .current_exercise()
        .ok_or(CoreError::InvalidSessionInvariant(
            "current exercise missing",
        ))?
        .clone();
    let was_first_submission = session.submissions_for_prompt == 0;
    session.submissions_for_prompt = session.submissions_for_prompt.saturating_add(1);
    session.active_response_ms = session
        .active_response_ms
        .saturating_add(pending.response_ms);

    let record = AttemptRecord {
        id: outcome.attempt_id,
        session_id: session.plan.session_id.clone(),
        profile_id: session.plan.profile_id.clone(),
        exercise_id: exercise.exercise_id,
        content_version: session.plan.content_version,
        mode: session.plan.mode,
        started_at: session.prompt_started_at,
        response_ms: pending.response_ms,
        correct: outcome.correct,
        hint_level: session.strongest_hint,
        submissions: session.submissions_for_prompt,
        diagnostic_category: (!outcome.correct)
            .then_some(outcome.diagnostic_category)
            .flatten(),
    };
    let evidence = AttemptEvidenceInput {
        correct: outcome.correct,
        hint_level: session.strongest_hint,
        target_time_ms: exercise.target_time_ms,
        response_time_ms: pending.response_ms,
    };
    let effects = vec![
        AppEffect::PersistAttempt(record),
        AppEffect::ApplySkillEvidence {
            profile_id: session.plan.profile_id.clone(),
            skill_ids: exercise.skill_ids,
            input: evidence,
            practiced_at: evaluated_at,
        },
    ];

    if session.plan.mode.is_scored() {
        session.score.apply_answer(
            outcome.correct,
            evidence.target_time_ms,
            evidence.response_time_ms,
            evidence.hint_level,
            &ScoringConfig::default(),
        );
    }
    if outcome.correct {
        session.correct_exercises = session.correct_exercises.saturating_add(1);
        if was_first_submission {
            session.first_try_correct_exercises =
                session.first_try_correct_exercises.saturating_add(1);
        }
        session.phase = SessionPhase::FeedbackShown;
    } else {
        session.incorrect_submissions = session.incorrect_submissions.saturating_add(1);
        session.phase = SessionPhase::Incorrect;
    }
    let finish_for_errors = !outcome.correct
        && session.plan.mode == Mode::Endless
        && session
            .plan
            .endless_error_limit
            .is_some_and(|limit| session.incorrect_submissions >= limit);
    Ok((
        effects,
        pending.advance_when_correct && outcome.correct,
        finish_for_errors,
    ))
}

pub(super) fn use_hint(
    model: &mut AppModel,
    level: HintLevel,
    action: &'static str,
) -> Result<Vec<AppEffect>, CoreError> {
    let session = session_mut(model, action)?;
    require_phase(
        session,
        action,
        &[
            SessionPhase::PromptShown,
            SessionPhase::AnswerEditing,
            SessionPhase::Incorrect,
        ],
    )?;
    if !session.hints_allowed() {
        return Err(CoreError::HintsDisabled);
    }
    session.strongest_hint = session.strongest_hint.strongest(level);
    session.assisted |= level.is_assisted();
    let exercise_id = session
        .current_exercise()
        .ok_or(CoreError::InvalidSessionInvariant(
            "current exercise missing",
        ))?
        .exercise_id
        .clone();
    Ok(vec![AppEffect::HintUsed {
        session_id: session.plan.session_id.clone(),
        exercise_id,
        level,
    }])
}

pub(super) fn fill_answer(
    model: &mut AppModel,
    answer: String,
    action: &'static str,
) -> Result<Vec<AppEffect>, CoreError> {
    if session_mut(model, action)?.plan.mode != Mode::Tutorial {
        return Err(CoreError::FillAnswerOutsideTutorial);
    }
    let effects = use_hint(model, HintLevel::FilledAnswer, action)?;
    let session = session_mut(model, action)?;
    session.answer = answer;
    session.phase = SessionPhase::AnswerEditing;
    Ok(effects)
}

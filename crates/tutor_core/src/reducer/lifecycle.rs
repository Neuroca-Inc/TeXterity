//! Session start, navigation, buffering, and terminal transitions.

use crate::{
    AppRoute, ChallengeResult, HintLevel, Mode, SessionExercise, SessionModel, SessionPhase,
    SessionPlan, TimestampMillis,
};

use super::{AppEffect, AppModel, CoreError};

pub(super) fn start_session(
    model: &mut AppModel,
    plan: SessionPlan,
) -> Result<Vec<AppEffect>, CoreError> {
    if model
        .session
        .as_ref()
        .is_some_and(|session| !session.phase.is_terminal())
    {
        return Err(CoreError::SessionAlreadyActive);
    }
    validate_plan(&plan)?;
    let session_id = plan.session_id.clone();
    model.session = Some(SessionModel::new(plan));
    model.route = AppRoute::Session(session_id);
    model.last_result = None;
    Ok(Vec::new())
}

fn validate_plan(plan: &SessionPlan) -> Result<(), CoreError> {
    if plan.exercises.is_empty() {
        return Err(CoreError::EmptySessionPlan);
    }
    if plan.mode == Mode::Challenge && plan.challenge_id.is_none() {
        return Err(CoreError::MissingChallengeId);
    }
    if matches!(plan.endless_error_limit, Some(0)) {
        return Err(CoreError::InvalidErrorLimit);
    }
    if let Some(exercise) = plan
        .exercises
        .iter()
        .find(|exercise| exercise.skill_ids.is_empty())
    {
        return Err(CoreError::ExerciseWithoutSkills(
            exercise.exercise_id.clone(),
        ));
    }
    Ok(())
}

pub(super) fn session_mut<'a>(
    model: &'a mut AppModel,
    action: &'static str,
) -> Result<&'a mut SessionModel, CoreError> {
    model
        .session
        .as_mut()
        .ok_or(CoreError::NoActiveSession(action))
}

pub(super) fn require_phase(
    session: &SessionModel,
    action: &'static str,
    allowed: &[SessionPhase],
) -> Result<(), CoreError> {
    if allowed.contains(&session.phase) {
        Ok(())
    } else {
        Err(CoreError::InvalidTransition {
            action,
            phase: session.phase,
        })
    }
}

pub(super) fn append_exercises(
    model: &mut AppModel,
    exercises: Vec<SessionExercise>,
    action: &'static str,
) -> Result<Vec<AppEffect>, CoreError> {
    let session = session_mut(model, action)?;
    if session.plan.mode != Mode::Endless {
        return Err(CoreError::EndlessOnly(action));
    }
    require_phase(
        session,
        action,
        &[
            SessionPhase::PromptShown,
            SessionPhase::AnswerEditing,
            SessionPhase::Incorrect,
            SessionPhase::FeedbackShown,
        ],
    )?;
    if let Some(exercise) = exercises.iter().find(|item| item.skill_ids.is_empty()) {
        return Err(CoreError::ExerciseWithoutSkills(
            exercise.exercise_id.clone(),
        ));
    }
    session.plan.exercises.extend(exercises);
    Ok(Vec::new())
}

pub(super) fn advance_exercise(
    model: &mut AppModel,
    prompt_started_at: TimestampMillis,
    action: &'static str,
) -> Result<Vec<AppEffect>, CoreError> {
    require_phase(
        session_mut(model, action)?,
        action,
        &[SessionPhase::FeedbackShown],
    )?;
    advance_after_feedback(model, prompt_started_at, action)
}

pub(super) fn advance_after_feedback(
    model: &mut AppModel,
    prompt_started_at: TimestampMillis,
    action: &'static str,
) -> Result<Vec<AppEffect>, CoreError> {
    let session = session_mut(model, action)?;
    if session.has_next_exercise() {
        session.current_index += 1;
        session.phase = SessionPhase::PromptShown;
        session.answer.clear();
        session.strongest_hint = HintLevel::None;
        session.submissions_for_prompt = 0;
        session.pending_submission = None;
        session.prompt_started_at = prompt_started_at;
        return Ok(Vec::new());
    }
    if session.plan.mode == Mode::Endless {
        return Ok(vec![AppEffect::RequestMoreExercises {
            session_id: session.plan.session_id.clone(),
            count: 16,
        }]);
    }
    complete_session(model, prompt_started_at)
}

pub(super) fn pause_session(
    model: &mut AppModel,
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
            SessionPhase::FeedbackShown,
        ],
    )?;
    session.phase_before_pause = Some(session.phase);
    session.phase = SessionPhase::Paused;
    Ok(Vec::new())
}

pub(super) fn resume_session(
    model: &mut AppModel,
    action: &'static str,
) -> Result<Vec<AppEffect>, CoreError> {
    let session = session_mut(model, action)?;
    require_phase(session, action, &[SessionPhase::Paused])?;
    session.phase = session
        .phase_before_pause
        .take()
        .unwrap_or(SessionPhase::PromptShown);
    Ok(Vec::new())
}

pub(super) fn abandon_session(
    model: &mut AppModel,
    action: &'static str,
) -> Result<Vec<AppEffect>, CoreError> {
    let session = session_mut(model, action)?;
    if session.phase.is_terminal() {
        return Err(CoreError::InvalidTransition {
            action,
            phase: session.phase,
        });
    }
    session.phase = SessionPhase::Abandoned;
    session.pending_submission = None;
    let session_id = session.plan.session_id.clone();
    model.route = AppRoute::Home;
    Ok(vec![AppEffect::SessionAbandoned(session_id)])
}

pub(super) fn finish_endless(
    model: &mut AppModel,
    finished_at: TimestampMillis,
    action: &'static str,
) -> Result<Vec<AppEffect>, CoreError> {
    let session = session_mut(model, action)?;
    if session.plan.mode != Mode::Endless {
        return Err(CoreError::EndlessOnly(action));
    }
    if session.phase.is_terminal() || session.phase == SessionPhase::Submitted {
        return Err(CoreError::InvalidTransition {
            action,
            phase: session.phase,
        });
    }
    complete_session(model, finished_at)
}

pub(super) fn complete_session(
    model: &mut AppModel,
    finished_at: TimestampMillis,
) -> Result<Vec<AppEffect>, CoreError> {
    let (result, challenge_result) = {
        let session = model
            .session
            .as_mut()
            .ok_or(CoreError::NoActiveSession("complete_session"))?;
        session.phase = SessionPhase::Completed;
        session.finished_at = Some(finished_at);
        session.pending_submission = None;
        let result = session.result(finished_at);
        let challenge_result =
            session
                .plan
                .challenge_id
                .clone()
                .map(|challenge_id| ChallengeResult {
                    challenge_id,
                    completed: true,
                    elapsed_ms: result.active_response_ms,
                    correct_exercises: result.correct_exercises,
                    first_try_correct_exercises: result.first_try_correct_exercises,
                    total_exercises: u32::try_from(session.plan.exercises.len())
                        .unwrap_or(u32::MAX),
                    assisted: result.assisted,
                    score: result.score,
                    completed_at: finished_at,
                });
        (result, challenge_result)
    };
    model.route = AppRoute::SessionResults(result.session_id.clone());
    model.last_result = Some(result.clone());
    let mut effects = vec![AppEffect::SessionCompleted(result)];
    if let Some(challenge) = challenge_result {
        effects.push(AppEffect::ChallengeCompleted(challenge));
    }
    Ok(effects)
}

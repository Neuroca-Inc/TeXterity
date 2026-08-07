use std::collections::{BTreeMap, BTreeSet};

use tutor_content::{ContentCatalog, ContentMode, Exercise, Lesson};
use tutor_core::{
    ChallengeId, EndlessVariant, ExerciseCandidate, ExerciseId, FocusConfig, FocusReason,
    FocusRecommendation, LessonId, Mode, ProfileId, SeededRng, SelectionFactors, SelectionState,
    Selector, SelectorConfig, SessionExercise, SessionId, SessionPlan, SkillId, SkillProgress,
    TimestampMillis, recommend_focus,
};

use crate::{AppError, AppResult};

const ENDLESS_BATCH: usize = 16;

#[derive(Debug)]
pub(crate) struct EndlessPlanner {
    candidates: Vec<ExerciseCandidate>,
    unlocked: BTreeSet<SkillId>,
    selector: Selector,
    random: SeededRng,
    state: SelectionState,
}

impl EndlessPlanner {
    pub(crate) fn new(
        catalog: &ContentCatalog,
        skills: &BTreeMap<SkillId, SkillProgress>,
        attempted: &BTreeSet<ExerciseId>,
        seed: u64,
        pool_id: Option<&str>,
    ) -> AppResult<Self> {
        let pool_exercises = pool_id
            .map(|pool_id| {
                catalog
                    .pools()
                    .iter()
                    .find(|pool| pool.id == pool_id)
                    .map(|pool| pool.exercise_ids.iter().cloned().collect::<BTreeSet<_>>())
                    .ok_or_else(|| AppError::MissingContent(format!("endless pool `{pool_id}`")))
            })
            .transpose()?;
        let candidates = eligible(catalog, Mode::Endless)
            .into_iter()
            .filter(|exercise| {
                pool_exercises
                    .as_ref()
                    .is_none_or(|exercise_ids| exercise_ids.contains(&exercise.id))
            })
            .map(|exercise| ExerciseCandidate {
                exercise_id: exercise.id.clone(),
                skill_ids: exercise.skills.clone(),
                prerequisite_skill_ids: exercise
                    .skills
                    .iter()
                    .flat_map(|id| {
                        catalog
                            .skill(id)
                            .into_iter()
                            .flat_map(|skill| skill.prerequisites.clone())
                    })
                    .collect(),
                is_new: !attempted.contains(&exercise.id),
                difficulty: exercise.difficulty,
                factors: selection_factors(exercise, skills),
            })
            .collect::<Vec<_>>();
        if candidates.is_empty() {
            return Err(AppError::NoExercises(pool_id.map_or_else(
                || "Endless Mode".to_owned(),
                |id| format!("pool `{id}`"),
            )));
        }
        let unlocked = catalog
            .skills()
            .iter()
            .filter(|skill| {
                skill.prerequisites.is_empty()
                    || skill.prerequisites.iter().all(|prerequisite| {
                        skills
                            .get(prerequisite)
                            .is_some_and(|progress| progress.is_stable(&Default::default()))
                    })
            })
            .map(|skill| skill.id.clone())
            .collect();
        Ok(Self {
            candidates,
            unlocked,
            selector: Selector {
                config: SelectorConfig::default(),
            },
            random: SeededRng::new(seed),
            state: SelectionState::new(ENDLESS_BATCH)?,
        })
    }

    pub(crate) fn take(
        &mut self,
        catalog: &ContentCatalog,
        count: usize,
    ) -> AppResult<Vec<SessionExercise>> {
        let planned_length = self.state.selected_count().saturating_add(count);
        self.state.extend_planned_length(planned_length)?;
        let mut exercises = Vec::with_capacity(count);
        for _ in 0..count {
            let Some(candidate) = self.selector.select_next(
                &mut self.random,
                &self.candidates,
                &self.unlocked,
                &mut self.state,
            )?
            else {
                break;
            };
            let exercise = catalog
                .exercise(&candidate.exercise_id)
                .ok_or_else(|| AppError::MissingContent(candidate.exercise_id.to_string()))?;
            exercises.push(session_exercise(exercise));
        }
        if exercises.is_empty() {
            Err(AppError::NoExercises("Endless Mode".to_owned()))
        } else {
            Ok(exercises)
        }
    }
}

pub(crate) struct PlanContext {
    pub(crate) profile_id: ProfileId,
    pub(crate) session_id: SessionId,
    pub(crate) started_at: TimestampMillis,
}

pub(crate) fn lesson_plan(
    catalog: &ContentCatalog,
    lesson_id: &LessonId,
    mode: Mode,
    context: PlanContext,
) -> AppResult<SessionPlan> {
    let lesson = catalog
        .lesson(lesson_id)
        .ok_or_else(|| AppError::MissingContent(lesson_id.to_string()))?;
    let exercises = lesson
        .exercises
        .iter()
        .filter(|exercise| permits(exercise, mode))
        .map(session_exercise)
        .collect::<Vec<_>>();
    if exercises.is_empty() {
        return Err(AppError::NoExercises(mode_name(mode).to_owned()));
    }
    Ok(base_plan(
        context,
        mode,
        Some(lesson.id.clone()),
        None,
        lesson.version,
        exercises,
    ))
}

pub(crate) fn challenge_plan(
    catalog: &ContentCatalog,
    challenge_id: &ChallengeId,
    context: PlanContext,
) -> AppResult<SessionPlan> {
    let challenge = catalog
        .challenge(challenge_id)
        .ok_or_else(|| AppError::MissingContent(challenge_id.to_string()))?;
    let exercises = challenge
        .exercise_ids
        .iter()
        .map(|id| {
            catalog
                .exercise(id)
                .map(session_exercise)
                .ok_or_else(|| AppError::MissingContent(id.to_string()))
        })
        .collect::<AppResult<Vec<_>>>()?;
    Ok(base_plan(
        context,
        Mode::Challenge,
        lesson_for_challenge(catalog, challenge_id),
        Some(challenge_id.clone()),
        challenge.version,
        exercises,
    ))
}

pub(crate) fn focus_plan(
    catalog: &ContentCatalog,
    skills: &BTreeMap<SkillId, SkillProgress>,
    context: PlanContext,
) -> AppResult<(SessionPlan, Vec<FocusRecommendation>)> {
    let now = context.started_at;
    let progress = skills.values().cloned().collect::<Vec<_>>();
    let focus = recommend_focus(&progress, now, FocusConfig::default());
    let wanted = focus
        .recommendations
        .iter()
        .map(|item| item.skill_id.clone())
        .collect::<BTreeSet<_>>();
    let mut candidates = eligible(catalog, Mode::FocusPractice)
        .into_iter()
        .filter(|exercise| {
            wanted.is_empty() || exercise.skills.iter().any(|id| wanted.contains(id))
        })
        .collect::<Vec<_>>();
    if candidates.is_empty() {
        candidates = eligible(catalog, Mode::FocusPractice);
    }
    if candidates.is_empty() {
        return Err(AppError::NoExercises("Focus Practice".to_owned()));
    }
    let recommendations = if focus.recommendations.is_empty() {
        candidates
            .iter()
            .flat_map(|exercise| exercise.skills.iter())
            .collect::<BTreeSet<_>>()
            .into_iter()
            .take(3)
            .map(|skill_id| FocusRecommendation {
                skill_id: skill_id.clone(),
                reason: FocusReason::LowMastery { mastery: 0.0 },
            })
            .collect()
    } else {
        focus.recommendations
    };
    let exercises = candidates
        .iter()
        .cycle()
        .take(focus.target_exercises)
        .map(|exercise| session_exercise(exercise))
        .collect();
    Ok((
        base_plan(context, Mode::FocusPractice, None, None, 1, exercises),
        recommendations,
    ))
}

pub(crate) fn endless_plan(
    planner: &mut EndlessPlanner,
    catalog: &ContentCatalog,
    context: PlanContext,
    variant: EndlessVariant,
) -> AppResult<SessionPlan> {
    let exercises = planner.take(catalog, 16)?;
    let mut plan = base_plan(context, Mode::Endless, None, None, 1, exercises);
    plan.endless_variant = variant;
    plan.endless_error_limit = Some(10);
    Ok(plan)
}

fn base_plan(
    context: PlanContext,
    mode: Mode,
    lesson_id: Option<LessonId>,
    challenge_id: Option<ChallengeId>,
    content_version: u32,
    exercises: Vec<SessionExercise>,
) -> SessionPlan {
    SessionPlan {
        session_id: context.session_id,
        profile_id: context.profile_id,
        mode,
        lesson_id,
        challenge_id,
        content_version,
        started_at: context.started_at,
        exercises,
        endless_variant: EndlessVariant::Practice,
        endless_error_limit: None,
    }
}

fn eligible(catalog: &ContentCatalog, mode: Mode) -> Vec<&Exercise> {
    catalog
        .exercises()
        .filter(|exercise| permits(exercise, mode))
        .collect()
}

fn permits(exercise: &Exercise, mode: Mode) -> bool {
    let content_mode = match mode {
        Mode::Tutorial => ContentMode::Tutorial,
        Mode::Learning => ContentMode::Learning,
        Mode::Challenge => ContentMode::Challenge,
        Mode::Endless => ContentMode::Endless,
        Mode::FocusPractice => ContentMode::Focus,
    };
    exercise.allowed_modes.contains(&content_mode)
}

fn session_exercise(exercise: &Exercise) -> SessionExercise {
    SessionExercise {
        exercise_id: exercise.id.clone(),
        skill_ids: exercise.skills.clone(),
        target_time_ms: exercise.target_time_ms,
    }
}

fn lesson_for_challenge(catalog: &ContentCatalog, challenge_id: &ChallengeId) -> Option<LessonId> {
    catalog
        .lessons()
        .iter()
        .find(|lesson| lesson.challenge_id.as_ref() == Some(challenge_id))
        .map(|lesson| lesson.id.clone())
}

fn selection_factors(
    exercise: &Exercise,
    skills: &BTreeMap<SkillId, SkillProgress>,
) -> SelectionFactors {
    let lowest = exercise
        .skills
        .iter()
        .filter_map(|id| skills.get(id).map(|item| item.mastery))
        .fold(1.0_f64, f64::min);
    SelectionFactors {
        weakness: 1.0 + (1.0 - lowest),
        ..SelectionFactors::default()
    }
}

pub(crate) fn lesson_unlocked(
    catalog: &ContentCatalog,
    lesson: &Lesson,
    progress: &BTreeMap<SkillId, SkillProgress>,
) -> bool {
    lesson.prerequisites.iter().all(|id| {
        catalog.skill(id).is_some()
            && progress
                .get(id)
                .is_some_and(|item| item.is_stable(&Default::default()))
    })
}

pub(crate) const fn mode_name(mode: Mode) -> &'static str {
    match mode {
        Mode::Tutorial => "Tutorial",
        Mode::Learning => "Learning Mode",
        Mode::Challenge => "Challenge Mode",
        Mode::Endless => "Endless Mode",
        Mode::FocusPractice => "Focus Practice",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn endless_uses_release_caps_and_authored_pool_membership() {
        let catalog = ContentCatalog::built_in().expect("catalog");
        let planner = EndlessPlanner::new(
            &catalog,
            &BTreeMap::new(),
            &BTreeSet::new(),
            7,
            Some("foundation"),
        )
        .expect("foundation planner");
        assert_eq!(planner.selector.config.maximum_skill_share, 0.40);
        assert_eq!(planner.selector.config.maximum_new_share, 0.30);
        let pool = catalog
            .pools()
            .iter()
            .find(|pool| pool.id == "foundation")
            .expect("foundation pool");
        let authored = pool.exercise_ids.iter().collect::<BTreeSet<_>>();
        assert!(
            planner
                .candidates
                .iter()
                .all(|candidate| authored.contains(&candidate.exercise_id))
        );
    }

    #[test]
    fn non_root_skills_require_stable_prerequisites() {
        let catalog = ContentCatalog::built_in().expect("catalog");
        let planner = EndlessPlanner::new(&catalog, &BTreeMap::new(), &BTreeSet::new(), 11, None)
            .expect("planner");
        assert!(planner.unlocked.contains(&SkillId::from("syntax.braces")));
        assert!(
            !planner
                .unlocked
                .contains(&SkillId::from("math.superscript"))
        );
        let superscript = catalog
            .lesson(&LessonId::from("foundation.superscript"))
            .expect("lesson");
        assert!(!lesson_unlocked(&catalog, superscript, &BTreeMap::new()));
    }
}

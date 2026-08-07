use std::collections::{BTreeMap, BTreeSet};

use tutor_content::ContentCatalog;
use tutor_core::{
    AchievementRecord, AppAction, AppModel, AppRoute, ChallengeId, ChallengeRecord, EndlessVariant,
    ExerciseId, FocusRecommendation, LessonId, LessonProgress, Mode, ProfileId, SessionId,
    SessionPhase, SkillId, SkillProgress,
};
use tutor_latex::NodeId;
use tutor_renderer_ratex::RatexEguiRenderer;
use tutor_storage::{Database, ProgressSummary, ResetScope};

use crate::clock::{PromptClock, wall_clock_now};
use crate::planner::{self, EndlessPlanner, PlanContext};
use crate::settings::AppSettings;
use crate::tutorial::TutorialState;
use crate::{AppError, AppPaths, AppResult, PreparedFormula};

pub(crate) const SETTINGS_KEY: &str = "app_settings_v1";

/// Learner-facing result held in the fixed feedback area.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Feedback {
    Correct {
        detail: String,
    },
    Incorrect {
        message: String,
        repair_hint: Option<String>,
        learner_span: Option<(usize, usize)>,
    },
    Information(String),
}

/// Small state projection used by integration tests and diagnostics.
#[derive(Clone, Debug, PartialEq)]
pub struct RuntimeSnapshot {
    pub route: AppRoute,
    pub summary: ProgressSummary,
    pub tracked_skills: usize,
    pub completed_lessons: usize,
    pub current_exercise: Option<ExerciseId>,
}

/// Stateful native boundary around the pure reducer and synchronous local I/O.
#[derive(Debug)]
pub struct TutorRuntime {
    pub(crate) model: AppModel,
    pub(crate) catalog: ContentCatalog,
    pub(crate) database: Database,
    pub(crate) paths: AppPaths,
    pub(crate) profile_id: ProfileId,
    pub(crate) settings: AppSettings,
    pub(crate) summary: ProgressSummary,
    pub(crate) skills: BTreeMap<SkillId, SkillProgress>,
    pub(crate) lessons: BTreeMap<LessonId, LessonProgress>,
    pub(crate) challenge_records: BTreeMap<ChallengeId, ChallengeRecord>,
    pub(crate) achievements: Vec<AchievementRecord>,
    pub(crate) attempted: BTreeSet<ExerciseId>,
    pub(crate) selected_mode: Mode,
    pub(crate) endless_variant: EndlessVariant,
    pub(crate) endless_pool_id: Option<String>,
    pub(crate) endless_planner: Option<EndlessPlanner>,
    pub(crate) focus_recommendations: Vec<FocusRecommendation>,
    pub(crate) focus_before: BTreeMap<SkillId, f64>,
    pub(crate) skill_before: BTreeMap<SkillId, f64>,
    pub(crate) tutorial: Option<TutorialState>,
    pub(crate) renderer: RatexEguiRenderer,
    pub(crate) formula: Option<PreparedFormula>,
    pub(crate) feedback: Option<Feedback>,
    pub(crate) user_error: Option<String>,
    pub(crate) notification: Option<String>,
    pub(crate) recovery_notice: Option<String>,
    pub(crate) guide_visible: bool,
    pub(crate) challenge_hints_enabled: bool,
    pub(crate) hinted_regions: BTreeSet<NodeId>,
    pub(crate) pending_attempt: Option<tutor_core::AttemptRecord>,
    pub(crate) prompt_clock: PromptClock,
    pub(crate) id_counter: u64,
    pub(crate) longest_clean_streak: u32,
}

impl TutorRuntime {
    pub fn snapshot(&self) -> RuntimeSnapshot {
        RuntimeSnapshot {
            route: self.model.route.clone(),
            summary: self.summary,
            tracked_skills: self.skills.len(),
            completed_lessons: self.lessons.values().filter(|item| item.completed).count(),
            current_exercise: self.current_exercise_id().cloned(),
        }
    }

    pub fn model(&self) -> &AppModel {
        &self.model
    }

    pub fn catalog(&self) -> &ContentCatalog {
        &self.catalog
    }

    pub fn paths(&self) -> &AppPaths {
        &self.paths
    }

    pub fn settings(&self) -> &AppSettings {
        &self.settings
    }

    pub fn settings_mut(&mut self) -> &mut AppSettings {
        &mut self.settings
    }

    pub fn summary(&self) -> ProgressSummary {
        self.summary
    }

    pub fn skills(&self) -> &BTreeMap<SkillId, SkillProgress> {
        &self.skills
    }

    pub fn lessons(&self) -> &BTreeMap<LessonId, LessonProgress> {
        &self.lessons
    }

    pub fn achievements(&self) -> &[AchievementRecord] {
        &self.achievements
    }

    pub fn formula(&self) -> Option<&PreparedFormula> {
        self.formula.as_ref()
    }

    pub fn feedback(&self) -> Option<&Feedback> {
        self.feedback.as_ref()
    }

    pub fn selected_mode(&self) -> Mode {
        self.selected_mode
    }

    pub fn endless_pool_id(&self) -> Option<&str> {
        self.endless_pool_id.as_deref()
    }

    pub fn challenge_hints_enabled(&self) -> bool {
        self.challenge_hints_enabled
    }

    pub fn enable_challenge_hints(&mut self) {
        if self.selected_mode == Mode::Challenge {
            self.challenge_hints_enabled = true;
        }
    }

    pub fn focus_recommendations(&self) -> &[FocusRecommendation] {
        &self.focus_recommendations
    }

    pub fn focus_before(&self) -> &BTreeMap<SkillId, f64> {
        &self.focus_before
    }

    /// Mastery snapshot for every skill targeted by the most recent session.
    pub fn skill_before(&self) -> &BTreeMap<SkillId, f64> {
        &self.skill_before
    }

    pub fn current_exercise_id(&self) -> Option<&ExerciseId> {
        self.model
            .session
            .as_ref()
            .and_then(|session| session.current_exercise())
            .map(|exercise| &exercise.exercise_id)
    }

    pub fn current_exercise(&self) -> Option<&tutor_content::Exercise> {
        self.current_exercise_id()
            .and_then(|id| self.catalog.exercise(id))
    }

    pub fn navigate(&mut self, route: AppRoute) -> AppResult<()> {
        self.dispatch(AppAction::Navigate(route))
    }

    pub fn choose_mode(&mut self, mode: Mode) -> AppResult<()> {
        self.selected_mode = mode;
        match mode {
            Mode::Tutorial | Mode::Learning => self.navigate(AppRoute::Curriculum),
            Mode::Challenge => self.navigate(AppRoute::ModeSelect),
            Mode::Endless => self.start_endless_default(EndlessVariant::Practice),
            Mode::FocusPractice => self.start_focus(),
        }
    }

    pub fn open_lesson(&mut self, lesson_id: LessonId) -> AppResult<()> {
        self.navigate(AppRoute::LessonOverview(lesson_id))
    }

    pub fn start_lesson(&mut self, lesson_id: LessonId, mode: Mode) -> AppResult<()> {
        self.selected_mode = mode;
        self.dispatch(AppAction::StartLesson(lesson_id))
    }

    pub fn start_challenge(&mut self, challenge_id: ChallengeId) -> AppResult<()> {
        let context = self.plan_context();
        let plan = planner::challenge_plan(&self.catalog, &challenge_id, context)?;
        self.selected_mode = Mode::Challenge;
        self.begin_plan(plan)
    }

    pub fn start_focus(&mut self) -> AppResult<()> {
        let context = self.plan_context();
        let (plan, reasons) = planner::focus_plan(&self.catalog, &self.skills, context)?;
        self.focus_recommendations = reasons;
        self.focus_before = self
            .focus_recommendations
            .iter()
            .map(|item| {
                let mastery = self
                    .skills
                    .get(&item.skill_id)
                    .map_or(0.0, |progress| progress.mastery);
                (item.skill_id.clone(), mastery)
            })
            .collect();
        self.selected_mode = Mode::FocusPractice;
        self.begin_plan(plan)
    }

    pub fn start_endless(&mut self, seed: u64, variant: EndlessVariant) -> AppResult<()> {
        self.start_endless_with_pool(seed, variant, None)
    }

    pub fn start_endless_in_pool(
        &mut self,
        seed: u64,
        variant: EndlessVariant,
        pool_id: &str,
    ) -> AppResult<()> {
        self.start_endless_with_pool(seed, variant, Some(pool_id))
    }

    pub fn start_endless_pool_default(
        &mut self,
        variant: EndlessVariant,
        pool_id: &str,
    ) -> AppResult<()> {
        self.start_endless_with_pool(self.seed(), variant, Some(pool_id))
    }

    fn start_endless_with_pool(
        &mut self,
        seed: u64,
        variant: EndlessVariant,
        pool_id: Option<&str>,
    ) -> AppResult<()> {
        let mut planner =
            EndlessPlanner::new(&self.catalog, &self.skills, &self.attempted, seed, pool_id)?;
        let context = self.plan_context();
        let mut plan = planner::endless_plan(&mut planner, &self.catalog, context, variant)?;
        plan.endless_error_limit = Some(self.settings.endless_error_limit);
        self.endless_planner = Some(planner);
        self.endless_variant = variant;
        self.endless_pool_id = pool_id.map(str::to_owned);
        self.selected_mode = Mode::Endless;
        self.begin_plan(plan)
    }

    pub fn start_endless_default(&mut self, variant: EndlessVariant) -> AppResult<()> {
        self.start_endless(self.seed(), variant)
    }

    pub fn active_session_ms(&self) -> u64 {
        self.model.session.as_ref().map_or(0, |session| {
            session
                .active_response_ms
                .saturating_add(self.prompt_clock.active_millis())
        })
    }

    pub fn answer_changed(&mut self, answer: String) -> AppResult<()> {
        if !self.tutorial_ready() {
            return Err(AppError::TutorialPreludeIncomplete);
        }
        self.dispatch(AppAction::AnswerChanged(answer))
    }

    pub fn submit(&mut self, advance_when_correct: bool) -> AppResult<()> {
        self.submit_with_response_ms(self.prompt_clock.active_millis(), advance_when_correct)
    }

    pub fn submit_with_response_ms(
        &mut self,
        response_ms: u64,
        advance_when_correct: bool,
    ) -> AppResult<()> {
        if !self.tutorial_ready() {
            return Err(AppError::TutorialPreludeIncomplete);
        }
        self.dispatch(AppAction::SubmitAnswer {
            response_ms,
            advance_when_correct,
        })
    }

    pub fn advance(&mut self) -> AppResult<()> {
        self.dispatch(AppAction::AdvanceExercise {
            prompt_started_at: wall_clock_now(),
        })
    }

    pub fn finish_endless(&mut self) -> AppResult<()> {
        self.dispatch(AppAction::FinishSession {
            finished_at: wall_clock_now(),
        })
    }

    pub fn toggle_pause(&mut self) -> AppResult<()> {
        let paused = self
            .model
            .session
            .as_ref()
            .is_some_and(|session| session.phase == SessionPhase::Paused);
        self.dispatch(if paused {
            AppAction::ResumeSession
        } else {
            AppAction::PauseSession
        })?;
        self.prompt_clock.exclude(!paused);
        Ok(())
    }

    pub fn abandon_session(&mut self) -> AppResult<()> {
        self.prompt_clock.exclude(false);
        self.tutorial = None;
        self.dispatch(AppAction::AbandonSession)
    }

    pub fn toggle_guide(&mut self) -> AppResult<()> {
        if self.guide_visible {
            self.guide_visible = false;
            self.prompt_clock.exclude(false);
            return Ok(());
        }
        self.dispatch(AppAction::RevealWholeGuide)?;
        self.guide_visible = true;
        self.prompt_clock.exclude(true);
        Ok(())
    }

    pub fn fill_answer(&mut self) -> AppResult<()> {
        let answer = self
            .current_exercise()
            .map(|exercise| exercise.canonical_latex.clone())
            .ok_or_else(|| AppError::MissingContent("current exercise".to_owned()))?;
        self.dispatch(AppAction::FillAnswer(answer))
    }

    pub fn record_region_hint(&mut self, node: NodeId) -> AppResult<()> {
        if self.hinted_regions.contains(&node) || self.selected_mode == Mode::Tutorial {
            return Ok(());
        }
        if self.selected_mode == Mode::Challenge && !self.challenge_hints_enabled {
            return Ok(());
        }
        self.dispatch(AppAction::RevealRegionSyntax)?;
        self.hinted_regions.insert(node);
        Ok(())
    }

    pub fn save_settings(&mut self) -> AppResult<()> {
        self.settings.sanitize();
        self.database
            .save_setting(&self.profile_id, SETTINGS_KEY, &self.settings)?;
        self.feedback = Some(Feedback::Information("Settings saved locally.".to_owned()));
        Ok(())
    }

    pub fn export_profile(&mut self) -> AppResult<()> {
        let export = self.database.export_profile(&self.profile_id)?;
        let previous = export.write_atomic(&self.paths.default_export)?;
        let suffix = previous.map_or_else(String::new, |path| {
            format!(" The previous export was preserved at {}.", path.display())
        });
        self.feedback = Some(Feedback::Information(format!(
            "Progress exported to {}.{suffix}",
            self.paths.default_export.display()
        )));
        Ok(())
    }

    pub fn import_profile(&mut self) -> AppResult<()> {
        let export = tutor_storage::ProfileExport::read(&self.paths.default_export)?;
        if export.profile_id != self.profile_id {
            return Err(AppError::ImportProfileMismatch {
                found: export.profile_id.to_string(),
                expected: self.profile_id.to_string(),
            });
        }
        self.database.import_profile(&export)?;
        self.reload_progress()?;
        self.feedback = Some(Feedback::Information(
            "Progress import completed.".to_owned(),
        ));
        Ok(())
    }

    pub fn reset_progress(&mut self, scope: ResetScope) -> AppResult<()> {
        self.database.reset_profile(&self.profile_id, scope)?;
        if scope == ResetScope::AllProfileData {
            self.settings = AppSettings::default();
        }
        self.reload_progress()?;
        self.feedback = Some(Feedback::Information(
            "The confirmed reset completed.".to_owned(),
        ));
        Ok(())
    }

    pub(crate) fn begin_plan(&mut self, plan: tutor_core::SessionPlan) -> AppResult<()> {
        self.prepare_session_state(&plan);
        self.dispatch(AppAction::StartSession(plan))
    }

    pub(crate) fn exclude_prompt_time(&mut self, excluded: bool) {
        self.prompt_clock.exclude(excluded);
    }

    pub(crate) fn plan_context(&mut self) -> PlanContext {
        self.id_counter = self.id_counter.saturating_add(1);
        let now = wall_clock_now();
        PlanContext {
            profile_id: self.profile_id.clone(),
            session_id: SessionId::from(format!("session-{}-{}", now.get(), self.id_counter)),
            started_at: now,
        }
    }

    pub(crate) fn reset_prompt_ui(&mut self) {
        self.feedback = None;
        self.guide_visible = false;
        self.hinted_regions.clear();
        self.prompt_clock.reset();
    }

    pub(crate) fn refresh_formula(&mut self) -> AppResult<()> {
        let Some(exercise) = self.current_exercise().cloned() else {
            self.formula = None;
            return Ok(());
        };
        self.formula = Some(PreparedFormula::prepare(&mut self.renderer, &exercise)?);
        Ok(())
    }

    pub(crate) fn reload_progress(&mut self) -> AppResult<()> {
        let export = self.database.export_profile(&self.profile_id)?;
        self.skills = export
            .skills
            .into_iter()
            .map(|item| (item.skill_id.clone(), item))
            .collect();
        self.lessons = export
            .lessons
            .into_iter()
            .map(|item| (item.lesson_id.clone(), item))
            .collect();
        self.attempted = export
            .attempts
            .into_iter()
            .map(|item| item.exercise_id)
            .collect();
        self.challenge_records = decode_values(export.challenge_records)
            .into_iter()
            .map(|item: ChallengeRecord| (item.challenge_id.clone(), item))
            .collect();
        self.achievements = decode_values(export.achievements);
        self.summary = self.database.progress_summary(&self.profile_id)?;
        Ok(())
    }

    fn seed(&self) -> u64 {
        let mut seed = 0xcbf2_9ce4_8422_2325_u64;
        for byte in self.profile_id.as_str().bytes() {
            seed ^= u64::from(byte);
            seed = seed.wrapping_mul(0x0000_0100_0000_01b3);
        }
        seed ^ u64::try_from(wall_clock_now().get()).unwrap_or_default()
    }
}

pub(crate) fn decode_values<T: serde::de::DeserializeOwned>(
    values: Vec<serde_json::Value>,
) -> Vec<T> {
    values
        .into_iter()
        .filter_map(|value| serde_json::from_value(value).ok())
        .collect()
}

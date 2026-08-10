use std::collections::VecDeque;

use tutor_content::{ExerciseContract, ExerciseStrictness};
use tutor_core::{
    AchievementMetrics, AppAction, AppEffect, ChallengeRecord, GradeOutcome, LessonProgress,
    MasteryConfig, SkillProgress, TimestampMillis, builtin_achievements, evaluate_achievements,
    reduce,
};
use tutor_latex::{
    CapabilityRegistry, DiagnosticCategory, GradeMatch, Grader, GradingRequest, Strictness,
};

use crate::clock::wall_clock_now;
use crate::formula::notation_profile;
use crate::planner;
use crate::runtime::{Feedback, TutorRuntime};
use crate::sound::SoundCue;
use crate::{AppError, AppResult};

impl TutorRuntime {
    pub(crate) fn dispatch(&mut self, action: AppAction) -> AppResult<()> {
        let previous_exercise = self.current_exercise_id().cloned();
        let effects = reduce(&mut self.model, action)?;
        let mut queue = VecDeque::from(effects);
        while let Some(effect) = queue.pop_front() {
            let nested = self.execute_effect(effect)?;
            queue.extend(nested);
        }
        let current_exercise = self.current_exercise_id().cloned();
        if current_exercise != previous_exercise {
            self.reset_prompt_ui();
            self.refresh_formula()?;
        } else if self.formula.is_none() && current_exercise.is_some() {
            self.refresh_formula()?;
        }
        if !self.tutorial_ready() {
            self.prompt_clock.exclude(true);
        }
        Ok(())
    }

    fn execute_effect(&mut self, effect: AppEffect) -> AppResult<Vec<AppEffect>> {
        match effect {
            AppEffect::LoadLesson(lesson_id) => {
                let context = self.plan_context();
                let plan =
                    planner::lesson_plan(&self.catalog, &lesson_id, self.selected_mode, context)?;
                self.prepare_session_state(&plan);
                reduce(&mut self.model, AppAction::StartSession(plan)).map_err(AppError::from)
            }
            AppEffect::GradeAnswer {
                exercise_id,
                answer,
                ..
            } => self.grade_answer(&exercise_id, &answer),
            AppEffect::PersistAttempt(attempt) => {
                self.pending_attempt = Some(attempt);
                Ok(Vec::new())
            }
            AppEffect::ApplySkillEvidence {
                profile_id,
                skill_ids,
                input,
                practiced_at,
            } => {
                self.persist_evidence(profile_id, skill_ids, input, practiced_at)?;
                Ok(Vec::new())
            }
            AppEffect::HintUsed { .. } => Ok(Vec::new()),
            AppEffect::RequestMoreExercises { count, .. } => {
                let planner =
                    self.endless_planner
                        .as_mut()
                        .ok_or(AppError::IncompletePersistence(
                            "Endless selector state missing",
                        ))?;
                let exercises = planner.take(&self.catalog, count)?;
                reduce(&mut self.model, AppAction::AppendExercises(exercises))
                    .map_err(AppError::from)
            }
            AppEffect::SessionCompleted(result) => {
                self.longest_clean_streak =
                    self.longest_clean_streak.max(result.longest_clean_streak);
                self.summary = self.database.progress_summary(&self.profile_id)?;
                self.evaluate_achievement_unlocks(result.finished_at)?;
                Ok(Vec::new())
            }
            AppEffect::ChallengeCompleted(result) => {
                let mut record = self
                    .challenge_records
                    .get(&result.challenge_id)
                    .cloned()
                    .unwrap_or_else(|| {
                        ChallengeRecord::new(self.profile_id.clone(), result.challenge_id.clone())
                    });
                record.apply_result(&result);
                self.database.save_challenge_record(
                    &self.profile_id,
                    record.challenge_id.as_str(),
                    &record,
                )?;
                self.challenge_records
                    .insert(record.challenge_id.clone(), record);
                self.evaluate_achievement_unlocks(result.completed_at)?;
                Ok(Vec::new())
            }
            AppEffect::SessionAbandoned(_) => Ok(Vec::new()),
        }
    }

    fn grade_answer(
        &mut self,
        exercise_id: &tutor_core::ExerciseId,
        answer: &str,
    ) -> AppResult<Vec<AppEffect>> {
        if self.settings.raw_answer_debug_logging {
            tracing::debug!(
                learner_answer = answer,
                "raw answer debug logging is explicitly enabled"
            );
        }
        let exercise = self
            .catalog
            .exercise(exercise_id)
            .ok_or_else(|| AppError::MissingContent(exercise_id.to_string()))?;
        let strictness = match exercise.strictness_override.unwrap_or_default() {
            ExerciseStrictness::Learning => Strictness::Learning,
            ExerciseStrictness::Canonical => Strictness::Canonical,
            ExerciseStrictness::ExactSource => Strictness::ExactSource,
        };
        let mut request = GradingRequest::new(&exercise.canonical_latex, answer);
        request.accepted_alternatives = exercise.accepted_alternatives.clone();
        if let ExerciseContract::SyntaxObjective { requirements, .. } = &exercise.prompt_contract {
            request.source_requirements.clone_from(requirements);
        }
        request.strictness = strictness;
        request.spacing_is_essential = exercise.spacing_is_essential;
        request.command_aliases = CapabilityRegistry::builtin().learning_aliases();
        request.macro_profile = Some(notation_profile(&exercise.notation_profile)?);
        let result = Grader.grade(&request);
        self.pending_sound = Some(if result.accepted {
            SoundCue::Correct
        } else {
            SoundCue::Incorrect
        });
        let first = result.diagnostics.first();
        self.feedback = if result.accepted {
            let detail = match result.matched {
                Some(GradeMatch::Alternative(_)) => {
                    "Correct — this authored equivalent has the same structure.".to_owned()
                }
                _ => "Correct — the structure matches the target.".to_owned(),
            };
            Some(Feedback::Correct { detail })
        } else {
            Some(Feedback::Incorrect {
                message: first.map_or_else(
                    || "This valid source does not match the target structure.".to_owned(),
                    |diagnostic| diagnostic.message.clone(),
                ),
                repair_hint: first.and_then(|diagnostic| diagnostic.repair_hint.clone()),
                learner_span: first
                    .and_then(|diagnostic| diagnostic.learner_span)
                    .map(|span| (span.start, span.end)),
            })
        };
        self.id_counter = self.id_counter.saturating_add(1);
        let now = wall_clock_now();
        let outcome = GradeOutcome {
            attempt_id: tutor_core::AttemptId::from(format!(
                "attempt-{}-{}",
                now.get(),
                self.id_counter
            )),
            correct: result.accepted,
            diagnostic_category: (!result.accepted).then(|| map_diagnostic(first)),
        };
        reduce(
            &mut self.model,
            AppAction::AnswerEvaluated {
                outcome,
                evaluated_at: now,
            },
        )
        .map_err(AppError::from)
    }

    fn persist_evidence(
        &mut self,
        profile_id: tutor_core::ProfileId,
        skill_ids: Vec<tutor_core::SkillId>,
        input: tutor_core::AttemptEvidenceInput,
        practiced_at: TimestampMillis,
    ) -> AppResult<()> {
        let attempt = self
            .pending_attempt
            .as_ref()
            .ok_or(AppError::IncompletePersistence("attempt record missing"))?;
        let config = MasteryConfig::default();
        let mut changed = Vec::with_capacity(skill_ids.len());
        for skill_id in skill_ids {
            let mut progress = self
                .skills
                .get(&skill_id)
                .cloned()
                .unwrap_or_else(|| SkillProgress::new(profile_id.clone(), skill_id.clone()));
            progress.apply_attempt(input, practiced_at, &config)?;
            changed.push(progress);
        }
        let lesson = self.updated_lesson_progress(input.correct, practiced_at);
        self.database
            .save_attempt_bundle(attempt, &changed, lesson.as_ref())?;
        self.attempted.insert(attempt.exercise_id.clone());
        for progress in changed {
            self.skills.insert(progress.skill_id.clone(), progress);
        }
        if let Some(progress) = lesson {
            self.lessons.insert(progress.lesson_id.clone(), progress);
        }
        self.pending_attempt = None;
        self.summary = self.database.progress_summary(&self.profile_id)?;
        self.evaluate_achievement_unlocks(practiced_at)?;
        Ok(())
    }

    fn updated_lesson_progress(
        &self,
        correct: bool,
        practiced_at: TimestampMillis,
    ) -> Option<LessonProgress> {
        let session = self.model.session.as_ref()?;
        if !matches!(
            session.plan.mode,
            tutor_core::Mode::Tutorial | tutor_core::Mode::Learning
        ) {
            return None;
        }
        let lesson_id = session.plan.lesson_id.clone()?;
        let total = u32::try_from(session.plan.exercises.len()).unwrap_or(u32::MAX);
        let mut progress = self.lessons.get(&lesson_id).cloned().unwrap_or_else(|| {
            LessonProgress::new(
                self.profile_id.clone(),
                lesson_id.clone(),
                session.plan.content_version,
                total,
            )
        });
        if correct {
            let completed =
                u32::try_from(session.current_index.saturating_add(1)).unwrap_or(u32::MAX);
            progress.record_steps(completed, practiced_at);
        } else {
            progress.last_practiced_at = Some(practiced_at);
        }
        Some(progress)
    }

    fn evaluate_achievement_unlocks(&mut self, at: TimestampMillis) -> AppResult<()> {
        let metrics = AchievementMetrics {
            attempts: u32::try_from(self.summary.attempts).unwrap_or(u32::MAX),
            independent_correct: self
                .skills
                .values()
                .map(|item| item.independent_correct_attempts)
                .sum(),
            lessons_completed: u32::try_from(self.summary.completed_lessons).unwrap_or(u32::MAX),
            stable_skills: u32::try_from(
                self.skills
                    .values()
                    .filter(|item| item.is_stable(&MasteryConfig::default()))
                    .count(),
            )
            .unwrap_or(u32::MAX),
            longest_clean_streak: self.longest_clean_streak,
            clean_challenges: u32::try_from(
                self.challenge_records
                    .values()
                    .filter(|item| item.best_clean_time_ms.is_some())
                    .count(),
            )
            .unwrap_or(u32::MAX),
        };
        let unlocked = evaluate_achievements(
            &self.profile_id,
            &builtin_achievements(),
            &self.achievements,
            metrics,
            at,
        );
        for unlock in unlocked {
            self.database.save_achievement(
                &self.profile_id,
                unlock.record.achievement_id.as_str(),
                &unlock.record,
            )?;
            self.achievements.push(unlock.record);
            self.notification = Some(format!(
                "Achievement unlocked: {} — {}",
                unlock.title, unlock.description
            ));
        }
        self.summary = self.database.progress_summary(&self.profile_id)?;
        Ok(())
    }
}

fn map_diagnostic(
    diagnostic: Option<&tutor_latex::AnswerDiagnostic>,
) -> tutor_core::DiagnosticCategory {
    match diagnostic.map(|item| item.category) {
        None => tutor_core::DiagnosticCategory::UnacceptedStructure,
        Some(
            DiagnosticCategory::Bounds | DiagnosticCategory::Lexical | DiagnosticCategory::Macro,
        ) => tutor_core::DiagnosticCategory::Lexical,
        Some(DiagnosticCategory::BraceMismatch | DiagnosticCategory::EnvironmentMismatch) => {
            tutor_core::DiagnosticCategory::DelimiterMismatch
        }
        Some(DiagnosticCategory::Unsupported) => tutor_core::DiagnosticCategory::UnsupportedCommand,
        Some(DiagnosticCategory::MissingArgument) => {
            tutor_core::DiagnosticCategory::MissingArgument
        }
        Some(DiagnosticCategory::ConstructMismatch) => {
            tutor_core::DiagnosticCategory::WrongConstruct
        }
        Some(DiagnosticCategory::SourceMismatch) => {
            tutor_core::DiagnosticCategory::UnacceptedStructure
        }
    }
}

use tutor_content::TutorialStep;
use tutor_core::{Mode, SessionPlan};

use crate::{AppError, AppResult, TutorRuntime};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TutorialStage {
    Explain,
    Demonstrate,
    CompleteFragment,
    Production,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct TutorialState {
    pub stage: TutorialStage,
    pub fragment_answer: String,
    pub fragment_error: Option<String>,
}

impl TutorRuntime {
    pub fn tutorial_state(&self) -> Option<&TutorialState> {
        self.tutorial.as_ref()
    }

    pub fn advance_tutorial_prelude(&mut self) -> AppResult<()> {
        let current = self
            .tutorial
            .as_ref()
            .ok_or(AppError::TutorialPreludeIncomplete)?
            .stage;
        let next = match current {
            TutorialStage::Explain => {
                if self.tutorial_has(TutorialStage::Demonstrate) {
                    TutorialStage::Demonstrate
                } else if self.tutorial_has(TutorialStage::CompleteFragment) {
                    TutorialStage::CompleteFragment
                } else {
                    TutorialStage::Production
                }
            }
            TutorialStage::Demonstrate => {
                if self.tutorial_has(TutorialStage::CompleteFragment) {
                    TutorialStage::CompleteFragment
                } else {
                    TutorialStage::Production
                }
            }
            TutorialStage::CompleteFragment => TutorialStage::CompleteFragment,
            TutorialStage::Production => TutorialStage::Production,
        };
        if let Some(state) = &mut self.tutorial {
            state.stage = next;
            state.fragment_error = None;
        }
        if next == TutorialStage::Production {
            self.prompt_clock.reset();
        } else {
            self.prompt_clock.exclude(true);
        }
        Ok(())
    }

    pub fn tutorial_fragment_changed(&mut self, value: String) -> AppResult<()> {
        let state = self
            .tutorial
            .as_mut()
            .ok_or(AppError::TutorialPreludeIncomplete)?;
        if state.stage != TutorialStage::CompleteFragment {
            return Err(AppError::TutorialPreludeIncomplete);
        }
        state.fragment_answer = value;
        state.fragment_error = None;
        Ok(())
    }

    pub fn submit_tutorial_fragment(&mut self) -> AppResult<bool> {
        let expected = self
            .tutorial_step(TutorialStage::CompleteFragment)
            .and_then(|step| match step {
                TutorialStep::CompleteFragment {
                    expected_fragment, ..
                } => Some(expected_fragment.clone()),
                _ => None,
            })
            .ok_or(AppError::TutorialPreludeIncomplete)?;
        let state = self
            .tutorial
            .as_mut()
            .ok_or(AppError::TutorialPreludeIncomplete)?;
        if state.stage != TutorialStage::CompleteFragment {
            return Err(AppError::TutorialPreludeIncomplete);
        }
        if state.fragment_answer.trim() == expected.trim() {
            state.stage = TutorialStage::Production;
            state.fragment_error = None;
            self.prompt_clock.reset();
            Ok(true)
        } else {
            state.fragment_error = Some(
                "That fragment does not yet match the missing source. Check its marker and grouping."
                    .to_owned(),
            );
            Ok(false)
        }
    }

    pub(crate) fn prepare_session_state(&mut self, plan: &SessionPlan) {
        self.challenge_hints_enabled = false;
        self.guide_visible = false;
        self.hinted_regions.clear();
        self.skill_before = plan
            .exercises
            .iter()
            .flat_map(|exercise| exercise.skill_ids.iter())
            .map(|skill_id| {
                let mastery = self
                    .skills
                    .get(skill_id)
                    .map_or(0.0, |progress| progress.mastery);
                (skill_id.clone(), mastery)
            })
            .collect();
        self.tutorial = (plan.mode == Mode::Tutorial).then(|| TutorialState {
            stage: self.first_tutorial_stage(plan),
            fragment_answer: String::new(),
            fragment_error: None,
        });
    }

    pub(crate) fn tutorial_ready(&self) -> bool {
        self.tutorial
            .as_ref()
            .is_none_or(|state| state.stage == TutorialStage::Production)
    }

    pub(crate) fn tutorial_hover_allowed(&self) -> bool {
        let Some(exercise_id) = self.current_exercise_id() else {
            return true;
        };
        !self.current_lesson_steps().iter().any(|step| {
            matches!(step, TutorialStep::ProduceWithoutHover { exercise_id: id } if id == exercise_id)
        })
    }

    pub(crate) fn tutorial_phase_label(&self) -> Option<&'static str> {
        let exercise_id = self.current_exercise_id()?;
        self.current_lesson_steps()
            .iter()
            .find_map(|step| match step {
                TutorialStep::ProduceWithHover { exercise_id: id } if id == exercise_id => {
                    Some("Produce with hover")
                }
                TutorialStep::ProduceWithoutHover { exercise_id: id } if id == exercise_id => {
                    Some("Produce without hover")
                }
                TutorialStep::Mix { exercise_ids } if exercise_ids.contains(exercise_id) => {
                    Some("Mix with prior syntax")
                }
                _ => None,
            })
    }

    pub(crate) fn tutorial_step(&self, stage: TutorialStage) -> Option<&TutorialStep> {
        self.current_lesson_steps().iter().find(|step| {
            matches!(
                (stage, step),
                (TutorialStage::Explain, TutorialStep::Explain { .. })
                    | (TutorialStage::Demonstrate, TutorialStep::Demonstrate { .. })
                    | (
                        TutorialStage::CompleteFragment,
                        TutorialStep::CompleteFragment { .. }
                    )
            )
        })
    }

    fn first_tutorial_stage(&self, plan: &SessionPlan) -> TutorialStage {
        let Some(lesson_id) = &plan.lesson_id else {
            return TutorialStage::Production;
        };
        let Some(lesson) = self.catalog.lesson(lesson_id) else {
            return TutorialStage::Production;
        };
        if lesson
            .tutorial_steps
            .iter()
            .any(|step| matches!(step, TutorialStep::Explain { .. }))
        {
            TutorialStage::Explain
        } else if lesson
            .tutorial_steps
            .iter()
            .any(|step| matches!(step, TutorialStep::Demonstrate { .. }))
        {
            TutorialStage::Demonstrate
        } else if lesson
            .tutorial_steps
            .iter()
            .any(|step| matches!(step, TutorialStep::CompleteFragment { .. }))
        {
            TutorialStage::CompleteFragment
        } else {
            TutorialStage::Production
        }
    }

    fn tutorial_has(&self, stage: TutorialStage) -> bool {
        self.tutorial_step(stage).is_some()
    }

    fn current_lesson_steps(&self) -> &[TutorialStep] {
        self.model
            .session
            .as_ref()
            .and_then(|session| session.plan.lesson_id.as_ref())
            .and_then(|lesson_id| self.catalog.lesson(lesson_id))
            .map_or(&[], |lesson| lesson.tutorial_steps.as_slice())
    }
}

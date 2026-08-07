use tutor_core::{AppRoute, ExerciseId};
use tutor_storage::ProgressSummary;

use crate::TutorRuntime;

/// Small state projection used by integration tests and diagnostics.
#[derive(Clone, Debug, PartialEq)]
pub struct RuntimeSnapshot {
    pub route: AppRoute,
    pub summary: ProgressSummary,
    pub tracked_skills: usize,
    pub completed_lessons: usize,
    pub current_exercise: Option<ExerciseId>,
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
}

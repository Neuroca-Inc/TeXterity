use std::collections::BTreeMap;

use serde::Deserialize;
use tutor_core::{ChallengeId, ExerciseId, LessonId, SkillId};

use crate::model::{CapabilityAsset, Challenge, CommandAsset, EndlessPool, Lesson, Skill};
use crate::{ContentError, ContentResult, FormulaValidator, ValidationReport};

#[derive(Deserialize)]
struct BuiltInCatalog {
    content_version: u32,
    #[allow(dead_code)]
    renderer_version: String,
    #[allow(dead_code)]
    font_version: String,
    skills: Vec<Skill>,
    lessons: Vec<Lesson>,
    commands: Vec<CommandAsset>,
    capabilities: Vec<CapabilityAsset>,
    challenges: Vec<Challenge>,
    pools: Vec<EndlessPool>,
}

/// Fully indexed immutable runtime content.
#[derive(Debug, Clone, Default)]
pub struct ContentCatalog {
    content_version: u32,
    pub(crate) skills: Vec<Skill>,
    pub(crate) lessons: Vec<Lesson>,
    pub(crate) commands: Vec<CommandAsset>,
    pub(crate) capabilities: Vec<CapabilityAsset>,
    pub(crate) challenges: Vec<Challenge>,
    pub(crate) pools: Vec<EndlessPool>,
    lesson_index: BTreeMap<LessonId, usize>,
    exercise_index: BTreeMap<ExerciseId, (usize, usize)>,
    skill_index: BTreeMap<SkillId, usize>,
    challenge_index: BTreeMap<ChallengeId, usize>,
}

impl ContentCatalog {
    /// Load the complete, versioned first-party catalog embedded in the executable.
    pub fn built_in() -> ContentResult<Self> {
        let source: BuiltInCatalog = parse_embedded(
            "content/generated/catalog.toml",
            include_str!("../../../content/generated/catalog.toml"),
        )?;
        let mut catalog = Self {
            content_version: source.content_version,
            skills: source.skills,
            lessons: source.lessons,
            commands: source.commands,
            capabilities: source.capabilities,
            challenges: source.challenges,
            pools: source.pools,
            ..Self::default()
        };
        catalog.rebuild_indexes();
        Ok(catalog)
    }

    /// Validate the complete catalog with a caller-selected formula backend.
    pub fn validate(
        &self,
        formula_validator: &impl FormulaValidator,
    ) -> Result<(), ValidationReport> {
        crate::validate::validate_catalog(self, formula_validator)
    }

    pub fn skills(&self) -> &[Skill] {
        &self.skills
    }

    pub fn lessons(&self) -> &[Lesson] {
        &self.lessons
    }

    pub fn commands(&self) -> &[CommandAsset] {
        &self.commands
    }

    pub fn capabilities(&self) -> &[CapabilityAsset] {
        &self.capabilities
    }

    pub fn challenges(&self) -> &[Challenge] {
        &self.challenges
    }

    pub fn pools(&self) -> &[EndlessPool] {
        &self.pools
    }

    pub fn lesson(&self, id: &LessonId) -> Option<&Lesson> {
        self.lesson_index.get(id).map(|index| &self.lessons[*index])
    }

    pub fn exercise(&self, id: &ExerciseId) -> Option<&crate::Exercise> {
        self.exercise_index
            .get(id)
            .map(|(lesson, exercise)| &self.lessons[*lesson].exercises[*exercise])
    }

    pub fn skill(&self, id: &SkillId) -> Option<&Skill> {
        self.skill_index.get(id).map(|index| &self.skills[*index])
    }

    pub fn challenge(&self, id: &ChallengeId) -> Option<&Challenge> {
        self.challenge_index
            .get(id)
            .map(|index| &self.challenges[*index])
    }

    pub fn exercises(&self) -> impl Iterator<Item = &crate::Exercise> {
        self.lessons
            .iter()
            .flat_map(|lesson| lesson.exercises.iter())
    }

    pub fn counts(&self) -> (usize, usize, usize, usize, usize) {
        (
            self.lessons.len(),
            self.exercises().count(),
            self.commands.len(),
            self.challenges.len(),
            self.pools.len(),
        )
    }

    /// Version of the embedded catalog, or zero for an unversioned custom pack.
    pub const fn content_version(&self) -> u32 {
        self.content_version
    }

    pub(crate) fn rebuild_indexes(&mut self) {
        self.lesson_index.clear();
        self.exercise_index.clear();
        self.skill_index.clear();
        self.challenge_index.clear();
        for (index, skill) in self.skills.iter().enumerate() {
            self.skill_index.insert(skill.id.clone(), index);
        }
        for (lesson_index, lesson) in self.lessons.iter().enumerate() {
            self.lesson_index.insert(lesson.id.clone(), lesson_index);
            for (exercise_index, exercise) in lesson.exercises.iter().enumerate() {
                self.exercise_index
                    .insert(exercise.id.clone(), (lesson_index, exercise_index));
            }
        }
        for (index, challenge) in self.challenges.iter().enumerate() {
            self.challenge_index.insert(challenge.id.clone(), index);
        }
    }
}

fn parse_embedded<T: for<'de> Deserialize<'de>>(path: &str, source: &str) -> ContentResult<T> {
    toml::from_str(source).map_err(|source| ContentError::Toml {
        path: path.into(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ScanFormulaValidator;

    #[test]
    fn complete_catalog_loads_and_validates() {
        let catalog = ContentCatalog::built_in().expect("built-in content should load");
        catalog
            .validate(&ScanFormulaValidator)
            .expect("built-in content should validate");
        assert!(
            catalog
                .exercise(&"foundation.superscript.001".into())
                .is_some()
        );
        assert_eq!(catalog.counts(), (36, 756, 250, 20, 6));
    }
}

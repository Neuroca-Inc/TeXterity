use serde::{Deserialize, Serialize};
use tutor_core::{ChallengeId, ExerciseId, LessonId, Mode, SkillId};
use tutor_latex::SourceRequirement;

fn default_version() -> u32 {
    1
}

fn default_mastery_threshold() -> f64 {
    0.8
}

fn default_notation_profile() -> String {
    "math.default".to_owned()
}

/// Skill node in the curriculum prerequisite graph.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Skill {
    pub id: SkillId,
    pub title: String,
    pub description: String,
    #[serde(default)]
    pub prerequisites: Vec<SkillId>,
    #[serde(default)]
    pub evidence: SkillEvidence,
}

/// Information that a prompt must expose before an exercise may credit a skill.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SkillEvidence {
    /// The rendered mathematical structure sufficiently determines the skill.
    #[default]
    VisibleStructure,
    /// The learner must be told which source construct to demonstrate.
    SourceObjective,
}

/// Content spelling for the five runtime modes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ContentMode {
    Tutorial,
    Learning,
    Challenge,
    Endless,
    Focus,
}

impl ContentMode {
    /// Convert content spelling to the domain mode.
    pub const fn domain(self) -> Mode {
        match self {
            Self::Tutorial => Mode::Tutorial,
            Self::Learning => Mode::Learning,
            Self::Challenge => Mode::Challenge,
            Self::Endless => Mode::Endless,
            Self::Focus => Mode::FocusPractice,
        }
    }
}

/// Formula surface selected by an exercise.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RenderSurface {
    MathInline,
    #[default]
    MathDisplay,
    MathMultiline,
    DocumentPreview,
}

/// Authored grading strictness override.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExerciseStrictness {
    #[default]
    Learning,
    Canonical,
    ExactSource,
}

/// What information the learner receives and what kind of production is graded.
///
/// This is intentionally separate from [`ExerciseStrictness`]. Observability is
/// a prompt contract; strictness controls how otherwise valid answers compare.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ExerciseContract {
    /// Reconstruct the mathematical structure visible in the rendered prompt.
    #[default]
    VisualReconstruction,
    /// Demonstrate source syntax that the rendering alone cannot identify.
    SyntaxObjective {
        instruction: String,
        requirements: Vec<SourceRequirement>,
    },
    /// Transcribe the explicitly shown canonical source spelling.
    ExactSource { instruction: String },
}

/// Per-node content customization resolved against a parsed canonical tree.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NodeHint {
    pub selector: String,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub explanation: Option<String>,
    #[serde(default)]
    pub source_fragment_override: Option<String>,
    #[serde(default)]
    pub pedagogical_priority: i16,
}

/// One source-production prompt.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Exercise {
    pub id: ExerciseId,
    #[serde(default = "default_version")]
    pub version: u32,
    pub canonical_latex: String,
    #[serde(default)]
    pub accepted_alternatives: Vec<String>,
    pub skills: Vec<SkillId>,
    pub difficulty: u8,
    pub target_time_ms: u64,
    #[serde(default)]
    pub explanation: String,
    #[serde(default)]
    pub prompt_contract: ExerciseContract,
    pub allowed_modes: Vec<ContentMode>,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default)]
    pub spacing_is_essential: bool,
    #[serde(default)]
    pub strictness_override: Option<ExerciseStrictness>,
    #[serde(default)]
    pub node_hint_overrides: Vec<NodeHint>,
    #[serde(default = "default_notation_profile")]
    pub notation_profile: String,
    #[serde(default)]
    pub required_capabilities: Vec<String>,
    #[serde(default)]
    pub render_surface: RenderSurface,
}

/// Guided lesson step.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum TutorialStep {
    Explain {
        command: String,
        text: String,
    },
    Demonstrate {
        latex: String,
        text: String,
    },
    CompleteFragment {
        latex: String,
        missing_selector: String,
        expected_fragment: String,
    },
    ProduceWithHover {
        exercise_id: ExerciseId,
    },
    ProduceWithoutHover {
        exercise_id: ExerciseId,
    },
    Mix {
        exercise_ids: Vec<ExerciseId>,
    },
    ReviewLater {
        skill_ids: Vec<SkillId>,
    },
}

/// Ordered lesson and its exercise pool.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Lesson {
    pub id: LessonId,
    #[serde(default = "default_version")]
    pub version: u32,
    pub track: String,
    pub title: String,
    pub description: String,
    #[serde(default)]
    pub prerequisites: Vec<SkillId>,
    #[serde(default)]
    pub introduces: Vec<SkillId>,
    #[serde(default = "default_mastery_threshold")]
    pub mastery_threshold: f64,
    #[serde(default)]
    pub challenge_id: Option<ChallengeId>,
    #[serde(default)]
    pub tutorial_steps: Vec<TutorialStep>,
    #[serde(default)]
    pub exercises: Vec<Exercise>,
}

/// Curated timed challenge.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Challenge {
    pub id: ChallengeId,
    #[serde(default = "default_version")]
    pub version: u32,
    pub title: String,
    pub description: String,
    pub exercise_ids: Vec<ExerciseId>,
    #[serde(default = "default_true")]
    pub clean_best_time: bool,
}

const fn default_true() -> bool {
    true
}

/// Deterministic mixed-practice pool.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EndlessPool {
    pub id: String,
    pub title: String,
    pub description: String,
    #[serde(default)]
    pub exercise_ids: Vec<ExerciseId>,
    #[serde(default)]
    pub tags: Vec<String>,
}

/// Support state declared by the renderer capability manifest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum SupportStatus {
    Native,
    MacroExpanded,
    TectonicValidationOnly,
    Unsupported,
}

impl SupportStatus {
    pub const fn live_supported(self) -> bool {
        matches!(self, Self::Native | Self::MacroExpanded)
    }
}

/// One renderer capability declaration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CapabilityAsset {
    pub id: String,
    pub status: SupportStatus,
    pub description: String,
}

/// Reference argument declaration.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommandArgumentAsset {
    pub name: String,
    pub kind: String,
}

/// Renderable command-reference example.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommandExampleAsset {
    pub source: String,
    pub description: String,
}

/// Searchable command, environment, or syntax reference entry.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CommandAsset {
    pub canonical: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    pub display_name: String,
    pub category: String,
    pub explanation: String,
    #[serde(default)]
    pub skills: Vec<SkillId>,
    pub capability_status: SupportStatus,
    #[serde(default)]
    pub arguments: Vec<CommandArgumentAsset>,
    #[serde(default)]
    pub examples: Vec<CommandExampleAsset>,
    #[serde(default)]
    pub macro_profile: Option<String>,
    #[serde(default)]
    pub expansion: Option<String>,
}

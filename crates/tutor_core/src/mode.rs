//! User modes, hint strength, and top-level application routes.

use serde::{Deserialize, Serialize};

use crate::{CommandId, LessonId, SessionId};

/// A learning or practice mode.
#[derive(Clone, Copy, Debug, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Mode {
    /// Guided first exposure with no score pressure.
    Tutorial,
    /// Active recall with optional local and whole-expression hints.
    Learning,
    /// Curated sequence with timing and clean-record tracking.
    Challenge,
    /// Adaptive mixed practice.
    Endless,
    /// Short repair session targeting weak or overdue skills.
    FocusPractice,
}

impl Mode {
    /// Returns whether points are accumulated in this mode.
    pub const fn is_scored(self) -> bool {
        matches!(self, Self::Challenge | Self::Endless)
    }
}

/// Hint policy for an Endless session.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Hash, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum EndlessVariant {
    /// Hints are available and their use is recorded.
    #[default]
    Practice,
    /// Hints are unavailable so all correct work is clean.
    Clean,
}

/// Strongest pedagogical assistance used during one attempt.
#[derive(
    Clone, Copy, Debug, Default, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize,
)]
#[serde(rename_all = "snake_case")]
pub enum HintLevel {
    /// No assistance.
    #[default]
    None,
    /// The construct name was revealed but not its source.
    RegionNameOnly,
    /// The exact source for one region was revealed.
    RegionSyntax,
    /// The complete canonical source was shown.
    WholeGuide,
    /// Tutorial explicitly inserted the canonical answer.
    FilledAnswer,
}

impl HintLevel {
    /// Returns the mastery independence multiplier from the specification.
    pub const fn independence_weight(self) -> f64 {
        match self {
            Self::None => 1.0,
            Self::RegionNameOnly => 0.85,
            Self::RegionSyntax => 0.65,
            Self::WholeGuide => 0.35,
            Self::FilledAnswer => 0.10,
        }
    }

    /// Returns whether this level counts as independent production.
    pub const fn is_independent(self) -> bool {
        matches!(self, Self::None | Self::RegionNameOnly)
    }

    /// Returns whether any assistance was used.
    pub const fn is_assisted(self) -> bool {
        !matches!(self, Self::None)
    }

    /// Combines two hint observations, retaining the stronger one.
    pub fn strongest(self, other: Self) -> Self {
        self.max(other)
    }
}

/// Current top-level application route.
#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum AppRoute {
    /// Landing page.
    #[default]
    Home,
    /// Mode-selection screen.
    ModeSelect,
    /// Curriculum browser.
    Curriculum,
    /// Lesson overview.
    LessonOverview(LessonId),
    /// Active session.
    Session(SessionId),
    /// Results for a completed session.
    SessionResults(SessionId),
    /// Skill and lesson progress.
    Progress,
    /// Searchable command reference, optionally focused on one command.
    CommandReference(Option<CommandId>),
    /// Achievement collection.
    Achievements,
    /// User settings.
    Settings,
    /// Version, license, and diagnostic information.
    About,
}

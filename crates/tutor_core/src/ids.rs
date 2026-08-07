//! Strongly typed identifiers shared by the domain-facing crates.

use std::fmt;

use serde::{Deserialize, Serialize};

macro_rules! string_id {
    ($name:ident, $doc:literal) => {
        #[doc = $doc]
        #[derive(Clone, Debug, Deserialize, Eq, Hash, Ord, PartialEq, PartialOrd, Serialize)]
        #[serde(transparent)]
        pub struct $name(String);

        impl $name {
            /// Creates an identifier from its stable serialized representation.
            pub fn new(value: impl Into<String>) -> Self {
                Self(value.into())
            }

            /// Returns the stable serialized representation.
            pub fn as_str(&self) -> &str {
                &self.0
            }

            /// Consumes the identifier and returns its string representation.
            pub fn into_inner(self) -> String {
                self.0
            }
        }

        impl From<&str> for $name {
            fn from(value: &str) -> Self {
                Self::new(value)
            }
        }

        impl From<String> for $name {
            fn from(value: String) -> Self {
                Self::new(value)
            }
        }

        impl AsRef<str> for $name {
            fn as_ref(&self) -> &str {
                self.as_str()
            }
        }

        impl fmt::Display for $name {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                formatter.write_str(self.as_str())
            }
        }
    };
}

string_id!(ProfileId, "Stable identifier for a local learner profile.");
string_id!(LessonId, "Stable, immutable identifier for a lesson.");
string_id!(
    SkillId,
    "Stable identifier for a skill in the prerequisite graph."
);
string_id!(ExerciseId, "Stable, immutable identifier for an exercise.");
string_id!(ChallengeId, "Stable identifier for a curated challenge.");
string_id!(
    SessionId,
    "Identifier for one tutorial or practice session."
);
string_id!(
    AttemptId,
    "Identifier for one evaluated learner submission."
);
string_id!(
    AchievementId,
    "Stable identifier for an achievement definition."
);
string_id!(
    CommandId,
    "Stable identifier for a command-reference entry."
);

#[cfg(test)]
mod tests {
    use super::{ExerciseId, LessonId};

    #[test]
    fn identifier_types_are_not_interchangeable() {
        let lesson = LessonId::from("lesson.foundation.braces");
        let exercise = ExerciseId::from("exercise.foundation.braces.1");

        assert_eq!(lesson.as_str(), "lesson.foundation.braces");
        assert_eq!(exercise.to_string(), "exercise.foundation.braces.1");
    }
}

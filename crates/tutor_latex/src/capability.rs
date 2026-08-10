use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};

mod builtins;

use builtins::builtin_commands;

/// Renderer/content capability state. Only `Native` and `MacroExpanded` are
/// lawful in built-in live mathematics lessons.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum CapabilityStatus {
    Native,
    MacroExpanded,
    TectonicValidationOnly,
    Unsupported,
}

impl CapabilityStatus {
    pub const fn is_live_supported(self) -> bool {
        matches!(self, Self::Native | Self::MacroExpanded)
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ArgumentKind {
    RequiredGroup,
    OptionalGroup,
    ScriptAtom,
    Delimiter,
    EnvironmentBody,
    RawText,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandArgument {
    pub name: String,
    pub kind: ArgumentKind,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandExample {
    pub source: String,
    pub description: String,
}

/// Renderer-independent registry DTO, suitable for TOML/JSON content assets.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandCapability {
    pub canonical: String,
    #[serde(default)]
    pub aliases: Vec<String>,
    pub display_name: String,
    pub category: String,
    pub explanation: String,
    #[serde(default)]
    pub skills: Vec<String>,
    pub capability_status: CapabilityStatus,
    #[serde(default)]
    pub arguments: Vec<CommandArgument>,
    #[serde(default)]
    pub examples: Vec<CommandExample>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub macro_profile: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expansion: Option<String>,
    #[serde(default)]
    pub equivalent_aliases_for_learning: Vec<String>,
}

impl CommandCapability {
    pub fn live_supported(&self) -> bool {
        self.capability_status.is_live_supported()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityGap {
    pub capability: String,
    pub status: CapabilityStatus,
    pub exercise_id: Option<String>,
    pub reason: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityReport {
    pub used: BTreeMap<String, CapabilityStatus>,
    pub gaps: Vec<CapabilityGap>,
}

impl CapabilityReport {
    pub fn is_live_supported(&self) -> bool {
        self.gaps.is_empty()
            && self
                .used
                .values()
                .copied()
                .all(CapabilityStatus::is_live_supported)
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CapabilityRegistry {
    commands: BTreeMap<String, CommandCapability>,
    aliases: BTreeMap<String, String>,
}

impl CapabilityRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn builtin() -> Self {
        let mut registry = Self::new();
        for command in builtin_commands() {
            registry
                .insert(command)
                .expect("the built-in capability registry is internally consistent");
        }
        registry
    }

    pub fn insert(&mut self, command: CommandCapability) -> Result<(), RegistryError> {
        validate_capability_identifier(&command.canonical)?;
        if self.commands.contains_key(&command.canonical) {
            return Err(RegistryError::DuplicateCommand(command.canonical));
        }
        let mut seen = BTreeSet::new();
        for alias in command
            .aliases
            .iter()
            .chain(command.equivalent_aliases_for_learning.iter())
        {
            validate_capability_identifier(alias)?;
            if !seen.insert(alias.clone()) || self.aliases.contains_key(alias) {
                return Err(RegistryError::DuplicateAlias(alias.clone()));
            }
            self.aliases
                .insert(alias.clone(), command.canonical.clone());
        }
        self.commands.insert(command.canonical.clone(), command);
        Ok(())
    }

    pub fn get(&self, command_or_alias: &str) -> Option<&CommandCapability> {
        let canonical = self
            .aliases
            .get(command_or_alias)
            .map_or(command_or_alias, String::as_str);
        self.commands.get(canonical)
    }

    pub fn canonical_name<'a>(&'a self, command_or_alias: &'a str) -> Option<&'a str> {
        self.aliases
            .get(command_or_alias)
            .map(String::as_str)
            .or_else(|| {
                self.commands
                    .contains_key(command_or_alias)
                    .then_some(command_or_alias)
            })
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &CommandCapability)> {
        self.commands
            .iter()
            .map(|(name, command)| (name.as_str(), command))
    }

    pub fn learning_aliases(&self) -> BTreeMap<String, String> {
        let mut aliases = BTreeMap::new();
        for command in self.commands.values() {
            for alias in &command.equivalent_aliases_for_learning {
                aliases.insert(alias.clone(), command.canonical.clone());
            }
        }
        aliases
    }

    pub fn report_for<'a>(
        &self,
        required: impl IntoIterator<Item = &'a str>,
        exercise_id: Option<&str>,
    ) -> CapabilityReport {
        let mut report = CapabilityReport::default();
        for name in required {
            let (canonical, status, reason) = if let Some(command) = self.get(name) {
                (
                    command.canonical.clone(),
                    command.capability_status,
                    format!(
                        "`{}` is {:?}.",
                        command.canonical, command.capability_status
                    ),
                )
            } else {
                (
                    name.to_owned(),
                    CapabilityStatus::Unsupported,
                    format!("`{name}` has no capability-registry entry."),
                )
            };
            report.used.insert(canonical.clone(), status);
            if !status.is_live_supported() {
                report.gaps.push(CapabilityGap {
                    capability: canonical,
                    status,
                    exercise_id: exercise_id.map(str::to_owned),
                    reason,
                });
            }
        }
        report
    }

    pub fn require_live<'a>(
        &self,
        required: impl IntoIterator<Item = &'a str>,
        exercise_id: Option<&str>,
    ) -> Result<CapabilityReport, LiveCapabilityError> {
        let report = self.report_for(required, exercise_id);
        if report.is_live_supported() {
            Ok(report)
        } else {
            Err(LiveCapabilityError { report })
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RegistryError {
    InvalidCommandName(String),
    DuplicateCommand(String),
    DuplicateAlias(String),
}

impl fmt::Display for RegistryError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCommandName(name) => {
                write!(formatter, "`{name}` is not a valid control-word name")
            }
            Self::DuplicateCommand(name) => write!(formatter, "duplicate command `{name}`"),
            Self::DuplicateAlias(name) => write!(formatter, "duplicate command alias `{name}`"),
        }
    }
}

impl std::error::Error for RegistryError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LiveCapabilityError {
    pub report: CapabilityReport,
}

impl fmt::Display for LiveCapabilityError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let first = self.report.gaps.first();
        if let Some(gap) = first {
            if let Some(exercise_id) = &gap.exercise_id {
                write!(
                    formatter,
                    "exercise `{exercise_id}` requires unavailable capability `{}` ({:?})",
                    gap.capability, gap.status
                )
            } else {
                write!(
                    formatter,
                    "required capability `{}` is unavailable ({:?})",
                    gap.capability, gap.status
                )
            }
        } else {
            formatter.write_str("one or more required capabilities are unavailable")
        }
    }
}

impl std::error::Error for LiveCapabilityError {}

fn validate_capability_identifier(name: &str) -> Result<(), RegistryError> {
    let valid_control_word = name.strip_prefix('\\').is_some_and(|stripped| {
        !stripped.is_empty()
            && stripped
                .chars()
                .all(|character| character.is_ascii_alphabetic())
    });
    let valid_control_symbol = name.strip_prefix('\\').is_some_and(|stripped| {
        let mut characters = stripped.chars();
        characters.next().is_some_and(|character| {
            !character.is_ascii_alphabetic()
                && !character.is_whitespace()
                && !character.is_control()
                && characters.next().is_none()
        })
    });
    let valid_syntax = matches!(name, "^" | "_" | "{}" | "&");
    let valid_namespaced = name
        .chars()
        .next()
        .is_some_and(|first| first.is_ascii_lowercase())
        && name.chars().all(|character| {
            character.is_ascii_alphabetic()
                || character.is_ascii_digit()
                || matches!(character, '.' | '_' | '-' | ':')
        });
    if !valid_control_word && !valid_control_symbol && !valid_syntax && !valid_namespaced {
        return Err(RegistryError::InvalidCommandName(name.to_owned()));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn test_command(canonical: &str, status: CapabilityStatus) -> CommandCapability {
        CommandCapability {
            canonical: canonical.to_owned(),
            aliases: Vec::new(),
            display_name: canonical.to_owned(),
            category: "test".to_owned(),
            explanation: "Test capability.".to_owned(),
            skills: Vec::new(),
            capability_status: status,
            arguments: Vec::new(),
            examples: Vec::new(),
            macro_profile: None,
            expansion: None,
            equivalent_aliases_for_learning: Vec::new(),
        }
    }

    #[test]
    fn validation_only_and_unknown_are_live_gaps() {
        let mut registry = CapabilityRegistry::new();
        registry
            .insert(test_command(
                "\\documentclass",
                CapabilityStatus::TectonicValidationOnly,
            ))
            .expect("insert command");
        let error = registry
            .require_live(["\\documentclass", "\\mystery"], Some("exercise.bad"))
            .expect_err("must reject live gaps");
        assert_eq!(error.report.gaps.len(), 2);
        assert_eq!(
            error.report.gaps[0].exercise_id.as_deref(),
            Some("exercise.bad")
        );
    }

    #[test]
    fn native_syntax_constructs_have_registry_entries() {
        let registry = CapabilityRegistry::builtin();
        for construct in ["{}", "^", "_", "\\,", "\\;", "\\!", "\\{"] {
            assert_eq!(
                registry.get(construct).map(|entry| entry.capability_status),
                Some(CapabilityStatus::Native)
            );
        }
    }

    #[test]
    fn builtins_cover_every_normative_family_and_advanced_command_class() {
        let registry = CapabilityRegistry::builtin();
        for capability in [
            "structure.fraction",
            "environment.multiline",
            "analysis.derivative",
            "category.notation",
            "geometry.forms",
            "tensor.notation",
            "relativity.notation",
            "quantum.braket",
            "qft.notation",
            "chemistry.mhchem",
            "units.physical",
            "proof.tree",
        ] {
            assert!(
                registry
                    .get(capability)
                    .is_some_and(CommandCapability::live_supported),
                "missing live capability {capability}"
            );
        }
        for command in [
            "\\frac", "\\sqrt", "\\sum", "\\nabla", "\\mathbb", "\\wedge", "\\bra", "\\ce", "\\pu",
            "\\AxiomC",
        ] {
            assert!(registry.get(command).is_some(), "missing command {command}");
        }
        assert!(registry.iter().count() >= 180);
    }

    #[test]
    fn builtins_publish_only_reviewed_visual_learning_aliases() {
        let registry = CapabilityRegistry::builtin();
        let aliases = registry.learning_aliases();
        for (alias, canonical) in [
            ("\\le", "\\leq"),
            ("\\ge", "\\geq"),
            ("\\ne", "\\neq"),
            ("\\rightarrow", "\\to"),
            ("\\wedge", "\\land"),
            ("\\vee", "\\lor"),
            ("\\lVert", "\\Vert"),
            ("\\rVert", "\\Vert"),
            ("\\nonumber", "\\notag"),
        ] {
            assert_eq!(aliases.get(alias).map(String::as_str), Some(canonical));
            assert_eq!(registry.canonical_name(alias), Some(canonical));
        }
        assert!(!aliases.contains_key("\\times"));
        assert!(!aliases.contains_key("\\cdot"));
    }
}

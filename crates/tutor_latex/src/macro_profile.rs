use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{CapabilityRegistry, CapabilityStatus, SourceSpan};

mod builtins;
mod expand;

#[cfg(test)]
mod tests;

const FORBIDDEN_COMMANDS: &[&str] = &[
    "\\catcode",
    "\\csname",
    "\\def",
    "\\documentclass",
    "\\else",
    "\\fi",
    "\\if",
    "\\include",
    "\\input",
    "\\loop",
    "\\newcommand",
    "\\openin",
    "\\openout",
    "\\read",
    "\\repeat",
    "\\usepackage",
    "\\write",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MacroLimits {
    pub max_depth: usize,
    pub max_expanded_bytes: usize,
    pub max_invocations: usize,
}

impl Default for MacroLimits {
    fn default() -> Self {
        Self {
            max_depth: 8,
            max_expanded_bytes: 65_536,
            max_invocations: 1_024,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MacroDefinition {
    /// Control word including its leading backslash.
    pub name: String,
    pub argument_count: u8,
    /// Deterministic template using `#1` through `#9` placeholders.
    pub expansion: String,
    #[serde(default)]
    pub required_capabilities: Vec<String>,
}

impl MacroDefinition {
    pub fn new(name: impl Into<String>, argument_count: u8, expansion: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            argument_count,
            expansion: expansion.into(),
            required_capabilities: Vec::new(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MacroProfile {
    pub id: String,
    pub version: u32,
    pub limits: MacroLimits,
    definitions: BTreeMap<String, MacroDefinition>,
}

impl MacroProfile {
    pub fn new(
        id: impl Into<String>,
        version: u32,
        definitions: impl IntoIterator<Item = MacroDefinition>,
        limits: MacroLimits,
    ) -> Result<Self, MacroProfileError> {
        let id = id.into();
        if !valid_profile_id(&id) {
            return Err(MacroProfileError::InvalidProfileId(id));
        }
        if version == 0 {
            return Err(MacroProfileError::InvalidVersion);
        }
        if limits.max_depth == 0 || limits.max_expanded_bytes == 0 || limits.max_invocations == 0 {
            return Err(MacroProfileError::InvalidLimits);
        }

        let mut by_name = BTreeMap::new();
        for definition in definitions {
            validate_definition(&definition)?;
            if by_name
                .insert(definition.name.clone(), definition)
                .is_some()
            {
                return Err(MacroProfileError::DuplicateDefinition);
            }
        }

        // Curriculum macros are deliberately non-recursive. Nested macro calls
        // remain possible through learner arguments and are bounded at runtime.
        let names: BTreeSet<&str> = by_name.keys().map(String::as_str).collect();
        for definition in by_name.values() {
            for command in control_words(&definition.expansion) {
                if names.contains(command.as_str()) {
                    return Err(MacroProfileError::RecursiveDefinition {
                        macro_name: definition.name.clone(),
                        referenced: command,
                    });
                }
            }
        }

        Ok(Self {
            id,
            version,
            limits,
            definitions: by_name,
        })
    }

    pub fn definitions(&self) -> impl Iterator<Item = &MacroDefinition> {
        self.definitions.values()
    }

    pub fn definition(&self, name: &str) -> Option<&MacroDefinition> {
        self.definitions.get(name)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BuiltinProfile {
    MathDefault,
    PhysicsQuantum,
    PhysicsRelativity,
    ScienceUnits,
}

#[derive(Clone, Debug, Default)]
pub struct MacroProfiles {
    profiles: BTreeMap<String, MacroProfile>,
}

impl MacroProfiles {
    pub fn builtin() -> Self {
        let mut profiles = BTreeMap::new();
        for kind in [
            BuiltinProfile::MathDefault,
            BuiltinProfile::PhysicsQuantum,
            BuiltinProfile::PhysicsRelativity,
            BuiltinProfile::ScienceUnits,
        ] {
            let profile = MacroProfile::builtin(kind);
            profiles.insert(profile.id.clone(), profile);
        }
        Self { profiles }
    }

    pub fn get(&self, id: &str) -> Option<&MacroProfile> {
        self.profiles.get(id)
    }

    pub fn insert(&mut self, profile: MacroProfile) -> Option<MacroProfile> {
        self.profiles.insert(profile.id.clone(), profile)
    }

    pub fn iter(&self) -> impl Iterator<Item = (&str, &MacroProfile)> {
        self.profiles
            .iter()
            .map(|(id, profile)| (id.as_str(), profile))
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpansionProvenance {
    pub profile_id: String,
    pub profile_version: u32,
    pub macro_name: String,
    pub invocation_span: SourceSpan,
    pub expansion_span: SourceSpan,
    pub depth: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExpansionMappingKind {
    Direct,
    MacroLiteral,
    MacroArgument,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpansionSegment {
    pub expanded_span: SourceSpan,
    pub original_span: SourceSpan,
    pub mapping_kind: ExpansionMappingKind,
    #[serde(default)]
    pub provenance: Vec<ExpansionProvenance>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ExpandedSource {
    pub original: String,
    pub expanded: String,
    pub segments: Vec<ExpansionSegment>,
}

impl ExpandedSource {
    pub fn identity(source: &str) -> Self {
        let segments = if source.is_empty() {
            Vec::new()
        } else {
            vec![ExpansionSegment {
                expanded_span: SourceSpan::new(0, source.len()),
                original_span: SourceSpan::new(0, source.len()),
                mapping_kind: ExpansionMappingKind::Direct,
                provenance: Vec::new(),
            }]
        };
        Self {
            original: source.to_owned(),
            expanded: source.to_owned(),
            segments,
        }
    }

    pub fn original_span_for(&self, expanded_span: SourceSpan) -> SourceSpan {
        mapped_original_span(&self.segments, expanded_span)
            .unwrap_or(SourceSpan::new(0, self.original.len()))
    }

    pub fn provenance_for(&self, expanded_span: SourceSpan) -> Vec<ExpansionProvenance> {
        let mut result = Vec::new();
        for segment in &self.segments {
            if segment.expanded_span.intersects(expanded_span) {
                for provenance in &segment.provenance {
                    if !result.contains(provenance) {
                        result.push(provenance.clone());
                    }
                }
            }
        }
        result.sort_by_key(|item| {
            (
                item.depth,
                item.invocation_span.start,
                item.macro_name.clone(),
            )
        });
        result
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MacroProfileError {
    InvalidProfileId(String),
    InvalidVersion,
    InvalidLimits,
    DuplicateDefinition,
    InvalidMacroName(String),
    TooManyArguments {
        macro_name: String,
        count: u8,
    },
    InvalidPlaceholder {
        macro_name: String,
        placeholder: u8,
    },
    ForbiddenCommand {
        macro_name: String,
        command: String,
    },
    UnapprovedExpansionCommand {
        macro_name: String,
        command: String,
    },
    RecursiveDefinition {
        macro_name: String,
        referenced: String,
    },
}

impl fmt::Display for MacroProfileError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "invalid macro profile: {self:?}")
    }
}

impl std::error::Error for MacroProfileError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MacroExpansionError {
    MissingArgument {
        macro_name: String,
        argument: u8,
        span: SourceSpan,
    },
    UnclosedArgument {
        macro_name: String,
        argument: u8,
        span: SourceSpan,
    },
    DepthLimit {
        limit: usize,
    },
    OutputLimit {
        limit: usize,
        span: SourceSpan,
    },
    InvocationLimit {
        limit: usize,
        span: SourceSpan,
    },
}

impl MacroExpansionError {
    pub const fn span(&self) -> Option<SourceSpan> {
        match self {
            Self::MissingArgument { span, .. }
            | Self::UnclosedArgument { span, .. }
            | Self::OutputLimit { span, .. }
            | Self::InvocationLimit { span, .. } => Some(*span),
            Self::DepthLimit { .. } => None,
        }
    }
}

impl fmt::Display for MacroExpansionError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::MissingArgument {
                macro_name,
                argument,
                ..
            } => write!(
                formatter,
                "`{macro_name}` is missing required argument {argument}"
            ),
            Self::UnclosedArgument {
                macro_name,
                argument,
                ..
            } => write!(
                formatter,
                "argument {argument} of `{macro_name}` has an unclosed group"
            ),
            Self::DepthLimit { limit } => {
                write!(formatter, "macro expansion exceeded depth limit {limit}")
            }
            Self::OutputLimit { limit, .. } => {
                write!(formatter, "macro expansion exceeded {limit} output bytes")
            }
            Self::InvocationLimit { limit, .. } => {
                write!(formatter, "macro expansion exceeded {limit} invocations")
            }
        }
    }
}

impl std::error::Error for MacroExpansionError {}

fn mapped_original_span(
    segments: &[ExpansionSegment],
    expanded_span: SourceSpan,
) -> Option<SourceSpan> {
    segments
        .iter()
        .filter(|segment| segment.expanded_span.intersects(expanded_span))
        .map(|segment| {
            if segment.expanded_span.len() == segment.original_span.len() {
                let start_offset = expanded_span
                    .start
                    .max(segment.expanded_span.start)
                    .saturating_sub(segment.expanded_span.start);
                let intersection_end = expanded_span.end.min(segment.expanded_span.end);
                let end_offset = intersection_end.saturating_sub(segment.expanded_span.start);
                SourceSpan::new(
                    segment.original_span.start + start_offset,
                    segment.original_span.start + end_offset,
                )
            } else {
                segment.original_span
            }
        })
        .reduce(SourceSpan::union)
}

fn validate_definition(definition: &MacroDefinition) -> Result<(), MacroProfileError> {
    if !valid_macro_name(&definition.name) {
        return Err(MacroProfileError::InvalidMacroName(definition.name.clone()));
    }
    if definition.argument_count > 9 {
        return Err(MacroProfileError::TooManyArguments {
            macro_name: definition.name.clone(),
            count: definition.argument_count,
        });
    }
    let bytes = definition.expansion.as_bytes();
    let mut index = 0_usize;
    while index < bytes.len() {
        if bytes[index] == b'#' {
            let placeholder = bytes.get(index + 1).copied().unwrap_or_default();
            if !placeholder.is_ascii_digit()
                || placeholder == b'0'
                || placeholder - b'0' > definition.argument_count
            {
                return Err(MacroProfileError::InvalidPlaceholder {
                    macro_name: definition.name.clone(),
                    placeholder: placeholder.saturating_sub(b'0'),
                });
            }
            index += 2;
        } else {
            index += 1;
        }
    }
    for command in control_words(&definition.expansion) {
        if FORBIDDEN_COMMANDS.contains(&command.as_str()) {
            return Err(MacroProfileError::ForbiddenCommand {
                macro_name: definition.name.clone(),
                command,
            });
        }
        let registry = CapabilityRegistry::builtin();
        if registry.get(&command).map(|entry| entry.capability_status)
            != Some(CapabilityStatus::Native)
        {
            return Err(MacroProfileError::UnapprovedExpansionCommand {
                macro_name: definition.name.clone(),
                command,
            });
        }
    }
    Ok(())
}

fn control_words(source: &str) -> Vec<String> {
    let mut result = Vec::new();
    let mut cursor = 0_usize;
    while cursor < source.len() {
        let Some(relative) = source[cursor..].find('\\') else {
            break;
        };
        let slash = cursor + relative;
        let after = slash + 1;
        let Some(first) = source.get(after..).and_then(|rest| rest.chars().next()) else {
            break;
        };
        if !first.is_ascii_alphabetic() {
            cursor = after + first.len_utf8();
            continue;
        }
        let mut end = after;
        for (relative_index, character) in source[after..].char_indices() {
            if !character.is_ascii_alphabetic() {
                break;
            }
            end = after + relative_index + character.len_utf8();
        }
        result.push(source[slash..end].to_owned());
        cursor = end;
    }
    result
}

fn valid_macro_name(name: &str) -> bool {
    name.strip_prefix('\\').is_some_and(|bare| {
        !bare.is_empty()
            && bare
                .chars()
                .all(|character| character.is_ascii_alphabetic())
    })
}

fn valid_profile_id(id: &str) -> bool {
    !id.is_empty()
        && id.split('.').all(|part| {
            !part.is_empty()
                && part.chars().all(|character| {
                    character.is_ascii_lowercase() || character.is_ascii_digit() || character == '_'
                })
        })
}

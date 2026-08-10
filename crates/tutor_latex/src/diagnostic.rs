use std::fmt;

use serde::{Deserialize, Serialize};

use crate::{CapabilityStatus, NodeId, SourceSpan};

/// Stable, machine-readable diagnostic identifiers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticCode {
    InputTooLong,
    TooManyTokens,
    NestingTooDeep,
    DanglingEscape,
    UnexpectedClosingBrace,
    UnclosedOpeningBrace,
    UnexpectedEnvironmentEnd,
    UnclosedEnvironment,
    MissingArgument,
    UnknownCommand,
    UnexpectedToken,
    InvalidMacroInvocation,
    MacroExpansionLimit,
    UnsupportedCapability,
    ConstructMismatch,
    SymbolMismatch,
    ExactSourceMismatch,
    SourceObjectiveMissing,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DiagnosticCategory {
    Bounds,
    Lexical,
    BraceMismatch,
    EnvironmentMismatch,
    Macro,
    MissingArgument,
    Unsupported,
    ConstructMismatch,
    SourceMismatch,
}

#[derive(
    Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum Severity {
    Information,
    Warning,
    #[default]
    Error,
}

/// A localized answer or parser diagnostic suitable for direct UI display.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct AnswerDiagnostic {
    pub code: DiagnosticCode,
    pub category: DiagnosticCategory,
    pub severity: Severity,
    pub message: String,
    pub learner_span: Option<SourceSpan>,
    pub expected_node: Option<NodeId>,
    pub repair_hint: Option<String>,
    pub renderer_support: Option<CapabilityStatus>,
}

impl AnswerDiagnostic {
    pub fn error(
        code: DiagnosticCode,
        category: DiagnosticCategory,
        message: impl Into<String>,
        learner_span: Option<SourceSpan>,
    ) -> Self {
        Self {
            code,
            category,
            severity: Severity::Error,
            message: message.into(),
            learner_span,
            expected_node: None,
            repair_hint: None,
            renderer_support: None,
        }
    }

    pub fn with_repair_hint(mut self, hint: impl Into<String>) -> Self {
        self.repair_hint = Some(hint.into());
        self
    }

    pub fn with_expected_node(mut self, node: NodeId) -> Self {
        self.expected_node = Some(node);
        self
    }

    pub fn with_renderer_support(mut self, status: CapabilityStatus) -> Self {
        self.renderer_support = Some(status);
        self
    }

    fn ordering_key(&self) -> (usize, usize, u8, DiagnosticCode) {
        let (start, length) = self
            .learner_span
            .map_or((usize::MAX, usize::MAX), |span| (span.start, span.len()));
        let reliability = match self.category {
            DiagnosticCategory::Bounds => 0,
            DiagnosticCategory::BraceMismatch | DiagnosticCategory::EnvironmentMismatch => 1,
            DiagnosticCategory::Lexical | DiagnosticCategory::MissingArgument => 2,
            DiagnosticCategory::Macro => 3,
            DiagnosticCategory::Unsupported => 4,
            DiagnosticCategory::ConstructMismatch | DiagnosticCategory::SourceMismatch => 5,
        };
        (start, length, reliability, self.code)
    }
}

/// A deterministic diagnostic collection. The first entry is the earliest,
/// smallest reliable correction and is therefore safe to present on its own.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DiagnosticSet(Vec<AnswerDiagnostic>);

impl DiagnosticSet {
    pub fn new(mut diagnostics: Vec<AnswerDiagnostic>) -> Self {
        diagnostics.sort_by_key(AnswerDiagnostic::ordering_key);
        diagnostics.dedup();
        Self(diagnostics)
    }

    pub fn one(diagnostic: AnswerDiagnostic) -> Self {
        Self(vec![diagnostic])
    }

    pub fn push(&mut self, diagnostic: AnswerDiagnostic) {
        self.0.push(diagnostic);
        self.0.sort_by_key(AnswerDiagnostic::ordering_key);
        self.0.dedup();
    }

    pub fn extend(&mut self, diagnostics: impl IntoIterator<Item = AnswerDiagnostic>) {
        self.0.extend(diagnostics);
        self.0.sort_by_key(AnswerDiagnostic::ordering_key);
        self.0.dedup();
    }

    pub fn first(&self) -> Option<&AnswerDiagnostic> {
        self.0.first()
    }

    pub fn as_slice(&self) -> &[AnswerDiagnostic] {
        &self.0
    }

    pub fn into_vec(self) -> Vec<AnswerDiagnostic> {
        self.0
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub fn len(&self) -> usize {
        self.0.len()
    }
}

impl IntoIterator for DiagnosticSet {
    type Item = AnswerDiagnostic;
    type IntoIter = std::vec::IntoIter<AnswerDiagnostic>;

    fn into_iter(self) -> Self::IntoIter {
        self.0.into_iter()
    }
}

impl fmt::Display for DiagnosticSet {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(first) = self.first() {
            write!(formatter, "{}", first.message)
        } else {
            formatter.write_str("no diagnostics")
        }
    }
}

impl std::error::Error for DiagnosticSet {}

use crate::{
    AnswerDiagnostic, DiagnosticCategory, DiagnosticCode, DiagnosticSet, ExpandedSource,
    MacroExpansionError, MacroProfile, MathTree, ScanLimits, SourceScanner,
};

mod commands;
mod constructs;
mod state;

#[cfg(test)]
mod tests;

use state::{ParserState, Stop};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParserLimits {
    pub scan: ScanLimits,
    pub max_nodes: usize,
    pub max_expanded_bytes: usize,
}

impl Default for ParserLimits {
    fn default() -> Self {
        Self {
            scan: ScanLimits::default(),
            max_nodes: 65_536,
            max_expanded_bytes: 65_536,
        }
    }
}

#[derive(Clone, Debug, Default)]
pub struct LatexParser {
    limits: ParserLimits,
}

impl LatexParser {
    pub const fn new(limits: ParserLimits) -> Self {
        Self { limits }
    }

    pub const fn limits(&self) -> ParserLimits {
        self.limits
    }

    pub fn parse(&self, source: &str) -> Result<MathTree, DiagnosticSet> {
        self.parse_internal(source, None)
    }

    pub fn parse_with_profile(
        &self,
        source: &str,
        profile: &MacroProfile,
    ) -> Result<MathTree, DiagnosticSet> {
        self.parse_internal(source, Some(profile))
    }

    fn parse_internal(
        &self,
        source: &str,
        profile: Option<&MacroProfile>,
    ) -> Result<MathTree, DiagnosticSet> {
        let scanner = SourceScanner::new(self.limits.scan);
        let original_scan = scanner.scan(source)?;
        if !original_scan.diagnostics().is_empty() {
            return Err(original_scan.diagnostics().clone());
        }

        let expanded = if let Some(profile) = profile {
            profile.expand(source).map_err(macro_diagnostic)?
        } else {
            ExpandedSource::identity(source)
        };
        if expanded.expanded.len() > self.limits.max_expanded_bytes {
            return Err(DiagnosticSet::one(AnswerDiagnostic::error(
                DiagnosticCode::MacroExpansionLimit,
                DiagnosticCategory::Bounds,
                format!(
                    "Expanded input exceeds the configured maximum of {} bytes.",
                    self.limits.max_expanded_bytes
                ),
                None,
            )));
        }

        let mut expanded_limits = self.limits.scan;
        expanded_limits.max_input_bytes = self.limits.max_expanded_bytes;
        let expanded_scan = SourceScanner::new(expanded_limits).scan(&expanded.expanded)?;
        if !expanded_scan.diagnostics().is_empty() {
            let translated = expanded_scan
                .diagnostics()
                .as_slice()
                .iter()
                .cloned()
                .map(|mut diagnostic| {
                    diagnostic.learner_span = diagnostic
                        .learner_span
                        .map(|span| expanded.original_span_for(span));
                    diagnostic
                })
                .collect();
            return Err(DiagnosticSet::new(translated));
        }

        let mut state = ParserState::new(
            expanded,
            expanded_scan.tokens().to_vec(),
            self.limits.max_nodes,
        );
        let root = state.parse_row(Stop::EndOfInput);
        if !state.diagnostics.is_empty() {
            return Err(DiagnosticSet::new(state.diagnostics));
        }
        let tree = MathTree {
            original_source: source.to_owned(),
            expanded_source: state.expanded.expanded,
            root,
            nodes: state.nodes,
        };
        debug_assert!(tree.validate_links().is_ok());
        Ok(tree)
    }
}

pub fn parse(source: &str) -> Result<MathTree, DiagnosticSet> {
    LatexParser::default().parse(source)
}

pub fn parse_with_profile(source: &str, profile: &MacroProfile) -> Result<MathTree, DiagnosticSet> {
    LatexParser::default().parse_with_profile(source, profile)
}

fn macro_diagnostic(error: MacroExpansionError) -> DiagnosticSet {
    let (code, category, hint) = match error {
        MacroExpansionError::MissingArgument { .. } => (
            DiagnosticCode::MissingArgument,
            DiagnosticCategory::MissingArgument,
            "Supply each required macro argument in braces.",
        ),
        MacroExpansionError::UnclosedArgument { .. } => (
            DiagnosticCode::UnclosedOpeningBrace,
            DiagnosticCategory::BraceMismatch,
            "Close the macro argument with `}`.",
        ),
        MacroExpansionError::DepthLimit { .. }
        | MacroExpansionError::OutputLimit { .. }
        | MacroExpansionError::InvocationLimit { .. } => (
            DiagnosticCode::MacroExpansionLimit,
            DiagnosticCategory::Bounds,
            "Use a smaller, non-recursive curriculum macro expression.",
        ),
    };
    DiagnosticSet::one(
        AnswerDiagnostic::error(code, category, error.to_string(), error.span())
            .with_repair_hint(hint),
    )
}

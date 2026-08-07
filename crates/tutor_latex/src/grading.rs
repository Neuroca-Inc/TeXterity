use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::{
    AnswerDiagnostic, DiagnosticCategory, DiagnosticCode, DiagnosticSet, MacroProfile,
    MathNodeKind, MathTree, NodeId, NormalizationOptions, NormalizedAnswer, SourceSpan, Strictness,
    normalize,
};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GradingRequest {
    pub canonical: String,
    pub learner: String,
    #[serde(default)]
    pub accepted_alternatives: Vec<String>,
    pub strictness: Strictness,
    pub allow_outer_math_delimiters: bool,
    pub spacing_is_essential: bool,
    #[serde(default)]
    pub command_aliases: BTreeMap<String, String>,
    pub macro_profile: Option<MacroProfile>,
}

impl GradingRequest {
    pub fn new(canonical: impl Into<String>, learner: impl Into<String>) -> Self {
        Self {
            canonical: canonical.into(),
            learner: learner.into(),
            accepted_alternatives: Vec::new(),
            strictness: Strictness::Learning,
            allow_outer_math_delimiters: true,
            spacing_is_essential: false,
            command_aliases: BTreeMap::new(),
            macro_profile: None,
        }
    }

    fn normalization_options(&self) -> NormalizationOptions {
        NormalizationOptions {
            strictness: self.strictness,
            allow_outer_math_delimiters: self.allow_outer_math_delimiters,
            spacing_is_essential: self.spacing_is_essential,
            command_aliases: self.command_aliases.clone(),
            macro_profile: self.macro_profile.clone(),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GradeMatch {
    Canonical,
    Alternative(usize),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GradeResult {
    pub accepted: bool,
    pub matched: Option<GradeMatch>,
    pub normalized_canonical: Option<NormalizedAnswer>,
    pub normalized_learner: Option<NormalizedAnswer>,
    pub diagnostics: DiagnosticSet,
}

#[derive(Clone, Debug, Default)]
pub struct Grader;

impl Grader {
    pub fn grade(&self, request: &GradingRequest) -> GradeResult {
        let options = request.normalization_options();
        let canonical = match normalize(&request.canonical, &options) {
            Ok(answer) => answer,
            Err(diagnostics) => {
                return GradeResult {
                    accepted: false,
                    matched: None,
                    normalized_canonical: None,
                    normalized_learner: None,
                    diagnostics,
                };
            }
        };
        let learner = match normalize(&request.learner, &options) {
            Ok(answer) => answer,
            Err(diagnostics) => {
                return GradeResult {
                    accepted: false,
                    matched: None,
                    normalized_canonical: Some(canonical),
                    normalized_learner: None,
                    diagnostics,
                };
            }
        };

        if learner.structural_key == canonical.structural_key {
            return accepted_result(canonical, learner, GradeMatch::Canonical);
        }

        for (index, alternative_source) in request.accepted_alternatives.iter().enumerate() {
            if let Ok(alternative) = normalize(alternative_source, &options)
                && learner.structural_key == alternative.structural_key
            {
                return accepted_result(canonical, learner, GradeMatch::Alternative(index));
            }
        }

        let diagnostic = if request.strictness == Strictness::ExactSource {
            AnswerDiagnostic::error(
                DiagnosticCode::ExactSourceMismatch,
                DiagnosticCategory::SourceMismatch,
                "The source does not match the required canonical spelling.",
                Some(SourceSpan::new(0, request.learner.len())),
            )
            .with_repair_hint(format!("Use the canonical source `{}`.", request.canonical))
        } else {
            first_mismatch(&canonical.tree, &learner.tree).unwrap_or_else(|| {
                AnswerDiagnostic::error(
                    DiagnosticCode::ConstructMismatch,
                    DiagnosticCategory::ConstructMismatch,
                    "The submitted structure does not match the target.",
                    Some(learner.tree.root().original_span),
                )
                .with_expected_node(canonical.tree.root)
            })
        };
        GradeResult {
            accepted: false,
            matched: None,
            normalized_canonical: Some(canonical),
            normalized_learner: Some(learner),
            diagnostics: DiagnosticSet::one(diagnostic),
        }
    }
}

pub fn grade(canonical: &str, learner: &str, strictness: Strictness) -> GradeResult {
    let mut request = GradingRequest::new(canonical, learner);
    request.strictness = strictness;
    Grader.grade(&request)
}

fn accepted_result(
    canonical: NormalizedAnswer,
    learner: NormalizedAnswer,
    matched: GradeMatch,
) -> GradeResult {
    GradeResult {
        accepted: true,
        matched: Some(matched),
        normalized_canonical: Some(canonical),
        normalized_learner: Some(learner),
        diagnostics: DiagnosticSet::default(),
    }
}

fn first_mismatch(expected: &MathTree, learner: &MathTree) -> Option<AnswerDiagnostic> {
    compare_nodes(expected, expected.root, learner, learner.root)
}

fn compare_nodes(
    expected: &MathTree,
    expected_id: NodeId,
    learner: &MathTree,
    learner_id: NodeId,
) -> Option<AnswerDiagnostic> {
    let expected_id = unwrap_insignificant(expected, expected_id);
    let learner_id = unwrap_insignificant(learner, learner_id);
    let expected_node = expected.node(expected_id)?;
    let learner_node = learner.node(learner_id)?;

    match (&expected_node.kind, &learner_node.kind) {
        (MathNodeKind::Symbol(expected_symbol), MathNodeKind::Symbol(learner_symbol)) => {
            (expected_symbol.source != learner_symbol.source).then(|| {
                AnswerDiagnostic::error(
                    DiagnosticCode::SymbolMismatch,
                    DiagnosticCategory::ConstructMismatch,
                    format!(
                        "Expected `{}`, but found `{}`.",
                        expected_symbol.source, learner_symbol.source
                    ),
                    Some(learner_node.original_span),
                )
                .with_expected_node(expected_id)
                .with_repair_hint(format!("Replace it with `{}`.", expected_symbol.source))
            })
        }
        (MathNodeKind::Command(expected_call), MathNodeKind::Command(learner_call)) => {
            if expected_call.name != learner_call.name {
                return Some(
                    AnswerDiagnostic::error(
                        DiagnosticCode::ConstructMismatch,
                        DiagnosticCategory::ConstructMismatch,
                        format!(
                            "Expected construct `{}`, but found `{}`.",
                            expected_call.name, learner_call.name
                        ),
                        Some(learner_node.original_span),
                    )
                    .with_expected_node(expected_id)
                    .with_repair_hint(format!("Use `{}` here.", expected_call.name)),
                );
            }
            compare_children(expected, expected_node, learner, learner_node)
        }
        (
            MathNodeKind::Scripts {
                base: expected_base,
                sub: expected_sub,
                sup: expected_sup,
            },
            MathNodeKind::Scripts {
                base: learner_base,
                sub: learner_sub,
                sup: learner_sup,
            },
        ) => {
            if expected_sub.is_some() != learner_sub.is_some()
                || expected_sup.is_some() != learner_sup.is_some()
            {
                let expected_name = if expected_sup.is_some() {
                    "a superscript"
                } else {
                    "a subscript"
                };
                let learner_name = if learner_sup.is_some() {
                    "a superscript"
                } else if learner_sub.is_some() {
                    "a subscript"
                } else {
                    "no script"
                };
                return Some(
                    AnswerDiagnostic::error(
                        DiagnosticCode::ConstructMismatch,
                        DiagnosticCategory::ConstructMismatch,
                        format!("Expected {expected_name}, but found {learner_name}."),
                        Some(learner_node.original_span),
                    )
                    .with_expected_node(expected_id),
                );
            }
            compare_nodes(expected, *expected_base, learner, *learner_base)
                .or_else(|| compare_optional(expected, *expected_sub, learner, *learner_sub))
                .or_else(|| compare_optional(expected, *expected_sup, learner, *learner_sup))
        }
        (MathNodeKind::Row(_), MathNodeKind::Row(_)) => {
            compare_children(expected, expected_node, learner, learner_node)
        }
        (expected_kind, learner_kind) if expected_kind.tag() == learner_kind.tag() => {
            compare_children(expected, expected_node, learner, learner_node)
        }
        _ => Some(
            AnswerDiagnostic::error(
                DiagnosticCode::ConstructMismatch,
                DiagnosticCategory::ConstructMismatch,
                format!(
                    "Expected a {:?} construct, but found {:?}.",
                    expected_node.kind.tag(),
                    learner_node.kind.tag()
                ),
                Some(learner_node.original_span),
            )
            .with_expected_node(expected_id),
        ),
    }
}

fn compare_optional(
    expected: &MathTree,
    expected_id: Option<NodeId>,
    learner: &MathTree,
    learner_id: Option<NodeId>,
) -> Option<AnswerDiagnostic> {
    match (expected_id, learner_id) {
        (Some(expected_id), Some(learner_id)) => {
            compare_nodes(expected, expected_id, learner, learner_id)
        }
        _ => None,
    }
}

fn compare_children(
    expected: &MathTree,
    expected_node: &crate::MathNode,
    learner: &MathTree,
    learner_node: &crate::MathNode,
) -> Option<AnswerDiagnostic> {
    for (expected_child, learner_child) in expected_node
        .children
        .iter()
        .zip(learner_node.children.iter())
    {
        if let Some(diagnostic) = compare_nodes(expected, *expected_child, learner, *learner_child)
        {
            return Some(diagnostic);
        }
    }
    if expected_node.children.len() != learner_node.children.len() {
        return Some(
            AnswerDiagnostic::error(
                DiagnosticCode::ConstructMismatch,
                DiagnosticCategory::ConstructMismatch,
                "The number of parts in this construct does not match the target.",
                Some(learner_node.original_span),
            )
            .with_expected_node(expected_node.id),
        );
    }
    None
}

fn unwrap_insignificant(tree: &MathTree, mut id: NodeId) -> NodeId {
    loop {
        let Some(node) = tree.node(id) else {
            return id;
        };
        match &node.kind {
            MathNodeKind::Group(body) => id = *body,
            MathNodeKind::Row(children) if children.len() == 1 => id = children[0],
            _ => return id,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn safe_script_grouping_is_accepted() {
        assert!(grade("x^{2}", "x^2", Strictness::Learning).accepted);
        assert!(grade("x^{2}", "x^2", Strictness::Canonical).accepted);
    }

    #[test]
    fn wrong_script_is_rejected_usefully() {
        let result = grade("x^{2}", "x_2", Strictness::Learning);
        assert!(!result.accepted);
        assert!(result.diagnostics.first().is_some_and(|diagnostic| {
            diagnostic.code == DiagnosticCode::ConstructMismatch
                && diagnostic.message.contains("superscript")
        }));
    }

    #[test]
    fn cdot_and_times_are_not_silently_equivalent() {
        let result = grade("a\\cdot b", "a\\times b", Strictness::Learning);
        assert!(!result.accepted);
        let diagnostic = result.diagnostics.first().expect("localized mismatch");
        assert_eq!(diagnostic.code, DiagnosticCode::ConstructMismatch);
        assert!(diagnostic.message.contains("\\cdot"));
        assert!(diagnostic.message.contains("\\times"));
    }

    #[test]
    fn authored_alternative_is_accepted() {
        let mut request = GradingRequest::new("a\\cdot b", "a\\times b");
        request.accepted_alternatives.push("a\\times b".to_owned());
        let result = Grader.grade(&request);
        assert_eq!(result.matched, Some(GradeMatch::Alternative(0)));
    }

    #[test]
    fn brace_error_wins_over_secondary_mismatches() {
        let result = grade("\\frac{1}{2}", "\\frac{1{2}", Strictness::Learning);
        assert!(!result.accepted);
        assert_eq!(
            result
                .diagnostics
                .first()
                .map(|diagnostic| diagnostic.category),
            Some(DiagnosticCategory::BraceMismatch)
        );
    }
}

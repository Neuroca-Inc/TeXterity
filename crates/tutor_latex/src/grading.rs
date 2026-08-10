use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::normalize::{is_ignored_spacing_node, structural_key_for};
use crate::{
    AnswerDiagnostic, DiagnosticCategory, DiagnosticCode, DiagnosticSet, MacroProfile,
    MathNodeKind, MathTree, NodeId, NodeSelector, NormalizationOptions, NormalizedAnswer,
    ScannedSource, SourceSpan, Strictness, Token, TokenKind, normalize, scan,
};

/// A source-level construct that a structurally correct answer must visibly
/// demonstrate before the exercise can be accepted.
///
/// These requirements are deliberately separate from [`Strictness`]: normal
/// reconstruction can continue to accept equivalent LaTeX while a
/// source-objective exercise can require one specifically taught construct.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum SourceRequirement {
    ExplicitGroup {
        skill: String,
        selector: NodeSelector,
        label: String,
    },
    Command {
        skill: String,
        selector: NodeSelector,
        command: String,
        label: String,
        minimum: usize,
    },
    Environment {
        skill: String,
        selector: NodeSelector,
        environment: String,
        label: String,
        minimum: usize,
    },
}

impl SourceRequirement {
    pub fn skill(&self) -> &str {
        match self {
            Self::ExplicitGroup { skill, .. }
            | Self::Command { skill, .. }
            | Self::Environment { skill, .. } => skill,
        }
    }

    pub fn selector(&self) -> &NodeSelector {
        match self {
            Self::ExplicitGroup { selector, .. }
            | Self::Command { selector, .. }
            | Self::Environment { selector, .. } => selector,
        }
    }

    pub fn label(&self) -> &str {
        match self {
            Self::ExplicitGroup { label, .. }
            | Self::Command { label, .. }
            | Self::Environment { label, .. } => label,
        }
    }

    pub const fn minimum(&self) -> usize {
        match self {
            Self::ExplicitGroup { .. } => 1,
            Self::Command { minimum, .. } | Self::Environment { minimum, .. } => *minimum,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct GradingRequest {
    pub canonical: String,
    pub learner: String,
    #[serde(default)]
    pub accepted_alternatives: Vec<String>,
    #[serde(default)]
    pub source_requirements: Vec<SourceRequirement>,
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
            source_requirements: Vec::new(),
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
            // Exact-source drills transcribe the source shown by the prompt.
            // `$...$`, `\(...\)`, and `\[...\]` are additional source, not
            // harmless presentation wrappers, in that contract.
            allow_outer_math_delimiters: self.allow_outer_math_delimiters
                && self.strictness != Strictness::ExactSource,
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

        let matched = if learner.structural_key == canonical.structural_key {
            Some(GradeMatch::Canonical)
        } else {
            request.accepted_alternatives.iter().enumerate().find_map(
                |(index, alternative_source)| {
                    normalize(alternative_source, &options)
                        .ok()
                        .filter(|alternative| learner.structural_key == alternative.structural_key)
                        .map(|_| GradeMatch::Alternative(index))
                },
            )
        };

        if let Some(matched) = matched {
            if let Some(diagnostic) =
                first_unmet_source_requirement(request, &canonical, &learner, &options)
            {
                return GradeResult {
                    accepted: false,
                    matched: None,
                    normalized_canonical: Some(canonical),
                    normalized_learner: Some(learner),
                    diagnostics: DiagnosticSet::one(diagnostic),
                };
            }
            return accepted_result(canonical, learner, matched);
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
            first_mismatch(&canonical.tree, &learner.tree, &options).unwrap_or_else(|| {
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

fn first_unmet_source_requirement(
    request: &GradingRequest,
    canonical: &NormalizedAnswer,
    learner: &NormalizedAnswer,
    options: &NormalizationOptions,
) -> Option<AnswerDiagnostic> {
    if request.source_requirements.is_empty() {
        return None;
    }
    let scanned = match scan(&request.learner) {
        Ok(scanned) => scanned,
        Err(diagnostics) => return diagnostics.first().cloned(),
    };
    request.source_requirements.iter().find_map(|requirement| {
        if source_requirement_is_met(requirement, canonical, learner, options, &scanned) {
            None
        } else {
            Some(source_objective_diagnostic(
                requirement,
                canonical,
                learner,
                options,
            ))
        }
    })
}

fn source_requirement_is_met(
    requirement: &SourceRequirement,
    canonical: &NormalizedAnswer,
    learner: &NormalizedAnswer,
    options: &NormalizationOptions,
    raw_scanned: &ScannedSource,
) -> bool {
    let Ok(scanned) = scan(&learner.source) else {
        return false;
    };
    match requirement {
        SourceRequirement::ExplicitGroup { selector, .. } => {
            let Ok(selected) = selector.resolve(&canonical.tree) else {
                return false;
            };
            let Some(selected_node) = canonical.tree.node(selected) else {
                return false;
            };
            let MathNodeKind::Group(body) = &selected_node.kind else {
                return false;
            };
            if !node_has_explicit_braces(&canonical.tree, selected) {
                return false;
            }
            let expected_body_key = structural_key_for(&canonical.tree, *body, options);
            let Some(expected_interval) = leaf_interval(&canonical.tree, selected, options) else {
                return false;
            };
            let scanned_groups = explicit_group_spans(&scanned);
            learner.tree.nodes.iter().any(|node| {
                let MathNodeKind::Group(body) = &node.kind else {
                    return false;
                };
                node_has_explicit_braces(&learner.tree, node.id)
                    && scanned_groups.contains(&node.original_span)
                    && leaf_interval(&learner.tree, node.id, options) == Some(expected_interval)
                    && structural_key_for(&learner.tree, *body, options) == expected_body_key
            })
        }
        SourceRequirement::Command {
            selector,
            command,
            minimum,
            ..
        } => {
            let Ok(selected) = selector.resolve(&canonical.tree) else {
                return false;
            };
            let Some(expected_interval) = leaf_interval(&canonical.tree, selected, options) else {
                return false;
            };
            let selected_is_ignored = is_ignored_spacing_node(&canonical.tree, selected, options);
            let expected_key = (!selected_is_ignored)
                .then(|| structural_key_for(&canonical.tree, selected, options));
            let scopes = learner
                .tree
                .nodes
                .iter()
                .filter(|node| {
                    leaf_interval(&learner.tree, node.id, options) == Some(expected_interval)
                        && if selected_is_ignored {
                            node_names_command(node, command)
                        } else {
                            expected_key.as_ref().is_some_and(|key| {
                                structural_key_for(&learner.tree, node.id, options) == *key
                            })
                        }
                })
                .map(|node| node.original_span)
                .collect::<Vec<_>>();
            let anchored = count_tokens_in_scopes(&scanned, &scopes, |token| {
                token_matches_command(token, command)
            });
            let present_in_raw = raw_scanned
                .tokens()
                .iter()
                .filter(|token| token_matches_command(token, command))
                .count();
            anchored.min(present_in_raw) >= *minimum
        }
        SourceRequirement::Environment {
            selector,
            environment,
            minimum,
            ..
        } => {
            let Ok(selected) = selector.resolve(&canonical.tree) else {
                return false;
            };
            let Some(expected_interval) = leaf_interval(&canonical.tree, selected, options) else {
                return false;
            };
            let Some(selected_node) = canonical.tree.node(selected) else {
                return false;
            };
            let scopes = learner
                .tree
                .nodes
                .iter()
                .filter(|node| {
                    leaf_interval(&learner.tree, node.id, options) == Some(expected_interval)
                        && environment_nodes_are_compatible(selected_node, node)
                })
                .map(|node| node.original_span)
                .collect::<Vec<_>>();
            let environment = normalized_environment_name(environment);
            let anchored = count_tokens_in_scopes(
                &scanned,
                &scopes,
                |token| matches!(&token.kind, TokenKind::BeginEnvironment(name) if name.as_str() == environment),
            );
            let present_in_raw = raw_scanned
                .tokens()
                .iter()
                .filter(|token| {
                    matches!(&token.kind, TokenKind::BeginEnvironment(name) if name.as_str() == environment)
                })
                .count();
            anchored.min(present_in_raw) >= *minimum
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct LeafInterval {
    start: usize,
    end: usize,
}

fn leaf_interval(
    tree: &MathTree,
    target: NodeId,
    options: &NormalizationOptions,
) -> Option<LeafInterval> {
    fn visit(
        tree: &MathTree,
        id: NodeId,
        target: NodeId,
        options: &NormalizationOptions,
        cursor: &mut usize,
        result: &mut Option<LeafInterval>,
    ) {
        let start = *cursor;
        let Some(node) = tree.node(id) else {
            return;
        };
        if node.children.is_empty() {
            if !is_ignored_spacing_node(tree, id, options) {
                *cursor += 1;
            }
        } else {
            for child in &node.children {
                visit(tree, *child, target, options, cursor, result);
            }
        }
        if id == target {
            *result = Some(LeafInterval {
                start,
                end: *cursor,
            });
        }
    }

    let mut cursor = 0;
    let mut result = None;
    visit(tree, tree.root, target, options, &mut cursor, &mut result);
    result
}

fn node_has_explicit_braces(tree: &MathTree, id: NodeId) -> bool {
    tree.node(id)
        .and_then(|node| node.original_fragment(tree))
        .is_some_and(|fragment| fragment.starts_with('{') && fragment.ends_with('}'))
}

fn node_names_command(node: &crate::MathNode, command: &str) -> bool {
    let command = with_command_slash(command);
    node.command_registry_link.as_deref() == Some(command.as_str())
        || matches!(&node.kind, MathNodeKind::Command(call) if call.name == command)
}

fn with_command_slash(command: &str) -> String {
    if command.starts_with('\\') {
        command.to_owned()
    } else {
        format!("\\{command}")
    }
}

fn environment_nodes_are_compatible(
    canonical: &crate::MathNode,
    learner: &crate::MathNode,
) -> bool {
    matches!(
        (&canonical.kind, &learner.kind),
        (MathNodeKind::Array { .. }, MathNodeKind::Array { .. })
            | (
                MathNodeKind::EquationGroup { .. },
                MathNodeKind::EquationGroup { .. }
            )
            | (MathNodeKind::ProofTree(_), MathNodeKind::ProofTree(_))
    )
}

fn objective_learner_span(
    requirement: &SourceRequirement,
    canonical: &NormalizedAnswer,
    learner: &NormalizedAnswer,
    options: &NormalizationOptions,
) -> SourceSpan {
    let Some(selected) = requirement.selector().resolve(&canonical.tree).ok() else {
        return learner.tree.root().original_span;
    };
    let Some(expected_interval) = leaf_interval(&canonical.tree, selected, options) else {
        return learner.tree.root().original_span;
    };
    if is_ignored_spacing_node(&canonical.tree, selected, options) {
        return leaf_boundary_span(&learner.tree, expected_interval.start, options);
    }
    let expected_key = match canonical.tree.node(selected).map(|node| &node.kind) {
        Some(MathNodeKind::Group(body))
            if matches!(requirement, SourceRequirement::ExplicitGroup { .. }) =>
        {
            structural_key_for(&canonical.tree, *body, options)
        }
        _ => structural_key_for(&canonical.tree, selected, options),
    };
    learner
        .tree
        .nodes
        .iter()
        .filter(|node| {
            leaf_interval(&learner.tree, node.id, options) == Some(expected_interval)
                && structural_key_for(&learner.tree, node.id, options) == expected_key
        })
        .max_by_key(|node| node.original_span.len())
        .map_or_else(
            || leaf_boundary_span(&learner.tree, expected_interval.start, options),
            |node| node.original_span,
        )
}

fn explicit_group_spans(scanned: &ScannedSource) -> Vec<SourceSpan> {
    let mut openings = Vec::new();
    let mut groups = Vec::new();
    for token in scanned.tokens() {
        match token.kind {
            TokenKind::BeginGroup => openings.push(token.span),
            TokenKind::EndGroup => {
                if let Some(opening) = openings.pop() {
                    groups.push(SourceSpan::new(opening.start, token.span.end));
                }
            }
            _ => {}
        }
    }
    groups
}

fn count_tokens_in_scopes(
    scanned: &ScannedSource,
    scopes: &[SourceSpan],
    predicate: impl Fn(&Token) -> bool,
) -> usize {
    scanned
        .tokens()
        .iter()
        .filter(|token| scopes.iter().any(|scope| scope.contains(token.span)) && predicate(token))
        .count()
}

fn leaf_boundary_span(
    tree: &MathTree,
    boundary: usize,
    options: &NormalizationOptions,
) -> SourceSpan {
    fn collect(
        tree: &MathTree,
        id: NodeId,
        options: &NormalizationOptions,
        spans: &mut Vec<SourceSpan>,
    ) {
        let Some(node) = tree.node(id) else {
            return;
        };
        if is_ignored_spacing_node(tree, id, options) {
            return;
        }
        let meaningful_children: Vec<_> = node
            .children
            .iter()
            .copied()
            .filter(|child| !is_ignored_spacing_node(tree, *child, options))
            .collect();
        if meaningful_children.is_empty() {
            spans.push(node.original_span);
        } else {
            for child in meaningful_children {
                collect(tree, child, options, spans);
            }
        }
    }

    let mut leaves = Vec::new();
    collect(tree, tree.root, options, &mut leaves);
    match (
        boundary.checked_sub(1).and_then(|index| leaves.get(index)),
        leaves.get(boundary),
    ) {
        (Some(previous), Some(next)) if previous.end <= next.start => {
            SourceSpan::new(previous.end, next.start)
        }
        (Some(previous), Some(_)) => SourceSpan::new(previous.end, previous.end),
        (None, Some(next)) => SourceSpan::new(next.start, next.start),
        (Some(previous), None) => SourceSpan::new(previous.end, previous.end),
        (None, None) => tree.root().original_span,
    }
}

fn token_matches_command(token: &Token, command: &str) -> bool {
    let command = command.strip_prefix('\\').unwrap_or(command);
    match &token.kind {
        TokenKind::ControlWord(name) => name == command,
        TokenKind::ControlSymbol(symbol) => {
            let mut characters = command.chars();
            characters.next() == Some(*symbol) && characters.next().is_none()
        }
        TokenKind::RowSeparator => command == "\\",
        _ => false,
    }
}

fn normalized_environment_name(environment: &str) -> &str {
    environment
        .strip_prefix("\\begin{")
        .and_then(|name| name.strip_suffix('}'))
        .unwrap_or(environment)
}

fn source_objective_diagnostic(
    requirement: &SourceRequirement,
    canonical: &NormalizedAnswer,
    learner: &NormalizedAnswer,
    options: &NormalizationOptions,
) -> AnswerDiagnostic {
    let expected_node = requirement.selector().resolve(&canonical.tree).ok();
    let span = objective_learner_span(requirement, canonical, learner, options);
    let repair_hint = match requirement {
        SourceRequirement::ExplicitGroup { .. } => {
            "Use explicit `{...}` braces around the indicated expression.".to_owned()
        }
        SourceRequirement::Command {
            command, minimum, ..
        } => format!(
            "Use `{command}` at least {} in the indicated expression.",
            times_phrase(*minimum)
        ),
        SourceRequirement::Environment {
            environment,
            minimum,
            ..
        } => format!(
            "Use the `{environment}` environment at least {} in the indicated expression.",
            times_phrase(*minimum)
        ),
    };
    let diagnostic = AnswerDiagnostic::error(
        DiagnosticCode::SourceObjectiveMissing,
        DiagnosticCategory::SourceMismatch,
        format!("Source objective not met: {}", requirement.label()),
        Some(span),
    )
    .with_repair_hint(repair_hint);
    if let Some(node) = expected_node {
        diagnostic.with_expected_node(node)
    } else {
        diagnostic
    }
}

fn times_phrase(minimum: usize) -> String {
    if minimum == 1 {
        "once".to_owned()
    } else {
        format!("{minimum} times")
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

fn first_mismatch(
    expected: &MathTree,
    learner: &MathTree,
    options: &NormalizationOptions,
) -> Option<AnswerDiagnostic> {
    compare_nodes(expected, expected.root, learner, learner.root, options)
}

fn compare_nodes(
    expected: &MathTree,
    expected_id: NodeId,
    learner: &MathTree,
    learner_id: NodeId,
    options: &NormalizationOptions,
) -> Option<AnswerDiagnostic> {
    let expected_id = unwrap_insignificant(expected, expected_id, options);
    let learner_id = unwrap_insignificant(learner, learner_id, options);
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
            compare_children(expected, expected_node, learner, learner_node, options)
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
            compare_nodes(expected, *expected_base, learner, *learner_base, options)
                .or_else(|| {
                    compare_optional(expected, *expected_sub, learner, *learner_sub, options)
                })
                .or_else(|| {
                    compare_optional(expected, *expected_sup, learner, *learner_sup, options)
                })
        }
        (MathNodeKind::Row(_), MathNodeKind::Row(_)) => {
            compare_children(expected, expected_node, learner, learner_node, options)
        }
        (expected_kind, learner_kind) if expected_kind.tag() == learner_kind.tag() => {
            compare_children(expected, expected_node, learner, learner_node, options)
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
    options: &NormalizationOptions,
) -> Option<AnswerDiagnostic> {
    match (expected_id, learner_id) {
        (Some(expected_id), Some(learner_id)) => {
            compare_nodes(expected, expected_id, learner, learner_id, options)
        }
        _ => None,
    }
}

fn compare_children(
    expected: &MathTree,
    expected_node: &crate::MathNode,
    learner: &MathTree,
    learner_node: &crate::MathNode,
    options: &NormalizationOptions,
) -> Option<AnswerDiagnostic> {
    let expected_children: Vec<_> = expected_node
        .children
        .iter()
        .copied()
        .filter(|child| !is_ignored_spacing_node(expected, *child, options))
        .collect();
    let learner_children: Vec<_> = learner_node
        .children
        .iter()
        .copied()
        .filter(|child| !is_ignored_spacing_node(learner, *child, options))
        .collect();
    for (expected_child, learner_child) in expected_children.iter().zip(&learner_children) {
        if let Some(diagnostic) =
            compare_nodes(expected, *expected_child, learner, *learner_child, options)
        {
            return Some(diagnostic);
        }
    }
    if expected_children.len() != learner_children.len() {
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

fn unwrap_insignificant(tree: &MathTree, mut id: NodeId, options: &NormalizationOptions) -> NodeId {
    loop {
        let Some(node) = tree.node(id) else {
            return id;
        };
        match &node.kind {
            MathNodeKind::Group(body) => id = *body,
            MathNodeKind::Row(children) => {
                let mut meaningful = children
                    .iter()
                    .copied()
                    .filter(|child| !is_ignored_spacing_node(tree, *child, options));
                let Some(only) = meaningful.next() else {
                    return id;
                };
                if meaningful.next().is_none() {
                    id = only;
                } else {
                    return id;
                }
            }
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

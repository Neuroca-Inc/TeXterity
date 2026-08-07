use std::fmt;
use std::str::FromStr;

use serde::{Deserialize, Serialize};

use crate::{MathNodeKind, MathTree, NodeId, NodeKindTag, SourceSpan};

/// Stable, content-time tree selector. Its string representation is preserved
/// verbatim in lesson data.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct NodeSelector(String);

impl NodeSelector {
    pub fn new(selector: impl Into<String>) -> Result<Self, SelectorError> {
        let selector = selector.into();
        parse_selector(&selector)?;
        Ok(Self(selector))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }

    pub fn resolve(&self, tree: &MathTree) -> Result<NodeId, SelectorError> {
        match parse_selector(&self.0)? {
            ParsedSelector::Node(id) => tree
                .node(id)
                .map(|_| id)
                .ok_or_else(|| SelectorError::NoMatch(self.0.clone())),
            ParsedSelector::Path(path) => {
                let mut current = tree.root;
                for child_index in path {
                    current = *tree
                        .node(current)
                        .and_then(|node| node.children.get(child_index))
                        .ok_or_else(|| SelectorError::NoMatch(self.0.clone()))?;
                }
                Ok(current)
            }
            ParsedSelector::Command { name, occurrence } => tree
                .nodes
                .iter()
                .filter(|node| match &node.kind {
                    MathNodeKind::Command(call) => call.name == name,
                    _ => node.command_registry_link.as_deref() == Some(name.as_str()),
                })
                .nth(occurrence)
                .map(|node| node.id)
                .ok_or_else(|| SelectorError::NoMatch(self.0.clone())),
            ParsedSelector::Kind { kind, occurrence } => tree
                .nodes
                .iter()
                .filter(|node| node.kind.tag() == kind)
                .nth(occurrence)
                .map(|node| node.id)
                .ok_or_else(|| SelectorError::NoMatch(self.0.clone())),
            ParsedSelector::Span(span) => tree
                .nodes
                .iter()
                .filter(|node| node.original_span == span)
                .min_by_key(|node| node.original_span.len())
                .map(|node| node.id)
                .ok_or_else(|| SelectorError::NoMatch(self.0.clone())),
        }
    }
}

impl FromStr for NodeSelector {
    type Err = SelectorError;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::new(value)
    }
}

impl fmt::Display for NodeSelector {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SelectorError {
    InvalidSyntax(String),
    UnknownKind(String),
    InvalidNumber(String),
    NoMatch(String),
}

impl fmt::Display for SelectorError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSyntax(value) => write!(formatter, "invalid node selector `{value}`"),
            Self::UnknownKind(value) => write!(formatter, "unknown node kind `{value}`"),
            Self::InvalidNumber(value) => write!(formatter, "invalid selector number `{value}`"),
            Self::NoMatch(value) => write!(formatter, "node selector `{value}` did not match"),
        }
    }
}

impl std::error::Error for SelectorError {}

enum ParsedSelector {
    Node(NodeId),
    Path(Vec<usize>),
    Command {
        name: String,
        occurrence: usize,
    },
    Kind {
        kind: NodeKindTag,
        occurrence: usize,
    },
    Span(SourceSpan),
}

fn parse_selector(selector: &str) -> Result<ParsedSelector, SelectorError> {
    if let Some(value) = selector.strip_prefix("node:") {
        return Ok(ParsedSelector::Node(NodeId(parse_u32(value)?)));
    }
    if let Some(value) = selector.strip_prefix("path:") {
        if value.is_empty() {
            return Ok(ParsedSelector::Path(Vec::new()));
        }
        let path = value
            .split('.')
            .map(parse_usize)
            .collect::<Result<Vec<_>, _>>()?;
        return Ok(ParsedSelector::Path(path));
    }
    if let Some(value) = selector.strip_prefix("command:") {
        let (name, occurrence) = split_occurrence(value)?;
        let name = if name.starts_with('\\') {
            name.to_owned()
        } else {
            format!("\\{name}")
        };
        return Ok(ParsedSelector::Command { name, occurrence });
    }
    if let Some(value) = selector.strip_prefix("kind:") {
        let (name, occurrence) = split_occurrence(value)?;
        return Ok(ParsedSelector::Kind {
            kind: parse_kind(name)?,
            occurrence,
        });
    }
    if let Some(value) = selector.strip_prefix("span:") {
        let (start, end) = value
            .split_once("..")
            .ok_or_else(|| SelectorError::InvalidSyntax(selector.to_owned()))?;
        let span = SourceSpan::new(parse_usize(start)?, parse_usize(end)?);
        if span.start > span.end {
            return Err(SelectorError::InvalidSyntax(selector.to_owned()));
        }
        return Ok(ParsedSelector::Span(span));
    }
    Err(SelectorError::InvalidSyntax(selector.to_owned()))
}

fn split_occurrence(value: &str) -> Result<(&str, usize), SelectorError> {
    if let Some((name, occurrence)) = value.rsplit_once('#') {
        if name.is_empty() {
            return Err(SelectorError::InvalidSyntax(value.to_owned()));
        }
        Ok((name, parse_usize(occurrence)?))
    } else if value.is_empty() {
        Err(SelectorError::InvalidSyntax(value.to_owned()))
    } else {
        Ok((value, 0))
    }
}

fn parse_kind(value: &str) -> Result<NodeKindTag, SelectorError> {
    match value {
        "row" => Ok(NodeKindTag::Row),
        "symbol" => Ok(NodeKindTag::Symbol),
        "command" => Ok(NodeKindTag::Command),
        "group" => Ok(NodeKindTag::Group),
        "fraction" => Ok(NodeKindTag::Fraction),
        "binomial" => Ok(NodeKindTag::Binomial),
        "radical" => Ok(NodeKindTag::Radical),
        "scripts" => Ok(NodeKindTag::Scripts),
        "operator" => Ok(NodeKindTag::Operator),
        "under_over" => Ok(NodeKindTag::UnderOver),
        "delimited" => Ok(NodeKindTag::Delimited),
        "accent" => Ok(NodeKindTag::Accent),
        "array" => Ok(NodeKindTag::Array),
        "equation_group" => Ok(NodeKindTag::EquationGroup),
        "chemistry" => Ok(NodeKindTag::Chemistry),
        "proof_tree" => Ok(NodeKindTag::ProofTree),
        "style" => Ok(NodeKindTag::Style),
        "text" => Ok(NodeKindTag::Text),
        "error" => Ok(NodeKindTag::Error),
        _ => Err(SelectorError::UnknownKind(value.to_owned())),
    }
}

fn parse_u32(value: &str) -> Result<u32, SelectorError> {
    value
        .parse()
        .map_err(|_| SelectorError::InvalidNumber(value.to_owned()))
}

fn parse_usize(value: &str) -> Result<usize, SelectorError> {
    value
        .parse()
        .map_err(|_| SelectorError::InvalidNumber(value.to_owned()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse;

    #[test]
    fn selectors_resolve_stably() {
        let tree = parse("x^{2}").expect("tree");
        let scripts = NodeSelector::new("kind:scripts#0")
            .expect("selector")
            .resolve(&tree)
            .expect("match");
        assert_eq!(
            tree.node(scripts).map(|node| node.kind.tag()),
            Some(NodeKindTag::Scripts)
        );
        assert_eq!(
            NodeSelector::new(format!("node:{}", scripts.0))
                .expect("selector")
                .resolve(&tree),
            Ok(scripts)
        );
    }
}

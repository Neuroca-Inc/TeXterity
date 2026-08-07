use serde::{Deserialize, Serialize};

use crate::{ExpansionProvenance, SourceSpan};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct NodeId(pub u32);

impl NodeId {
    pub const fn index(self) -> usize {
        self.0 as usize
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct LayoutRegionId(pub u64);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Symbol {
    pub source: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommandCall {
    pub name: String,
    #[serde(default)]
    pub optional_arguments: Vec<NodeId>,
    #[serde(default)]
    pub arguments: Vec<NodeId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct Delimiter(pub String);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Limits {
    Automatic,
    Limits,
    NoLimits,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct OperatorSymbol(pub String);

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AccentKind {
    Hat,
    WideHat,
    Bar,
    Overline,
    Underline,
    Tilde,
    WideTilde,
    Dot,
    DoubleDot,
    Vector,
    OverBrace,
    UnderBrace,
    Cancel,
    Named(String),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct EnvironmentKind(pub String);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColumnAlignment {
    Left,
    Center,
    Right,
    Relation,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct EquationRow {
    pub cells: Vec<NodeId>,
    pub tag: Option<NodeId>,
    pub numbered: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProofTreeNode {
    pub premises: Vec<NodeId>,
    pub conclusion: NodeId,
    pub label: Option<NodeId>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MathStyleChange {
    Display,
    Text,
    Script,
    ScriptScript,
    Roman,
    Bold,
    Blackboard,
    Calligraphic,
    Fraktur,
    SansSerif,
    Monospace,
    Named(String),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PedagogicalGrouping {
    Atomic,
    PreferSelf,
    PreferChildren,
    EnclosingConstruct,
    #[default]
    Inherit,
}

/// Tutor-owned lossless-enough semantic syntax kinds. Rendering-specific nodes
/// are intentionally absent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", content = "data", rename_all = "snake_case")]
pub enum MathNodeKind {
    Row(Vec<NodeId>),
    Symbol(Symbol),
    Command(CommandCall),
    Group(NodeId),
    Fraction {
        numerator: NodeId,
        denominator: NodeId,
    },
    Binomial {
        upper: NodeId,
        lower: NodeId,
    },
    Radical {
        index: Option<NodeId>,
        radicand: NodeId,
    },
    Scripts {
        base: NodeId,
        sub: Option<NodeId>,
        sup: Option<NodeId>,
    },
    Operator {
        symbol: OperatorSymbol,
        limits: Limits,
    },
    UnderOver {
        base: NodeId,
        under: Option<NodeId>,
        over: Option<NodeId>,
    },
    Delimited {
        left: Delimiter,
        body: NodeId,
        right: Delimiter,
    },
    Accent {
        kind: AccentKind,
        body: NodeId,
    },
    Array {
        environment: EnvironmentKind,
        rows: Vec<Vec<NodeId>>,
        alignment: Vec<ColumnAlignment>,
    },
    EquationGroup {
        environment: EnvironmentKind,
        rows: Vec<EquationRow>,
    },
    Chemistry(NodeId),
    ProofTree(ProofTreeNode),
    Style {
        style: MathStyleChange,
        body: NodeId,
    },
    Text(String),
    Error,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeKindTag {
    Row,
    Symbol,
    Command,
    Group,
    Fraction,
    Binomial,
    Radical,
    Scripts,
    Operator,
    UnderOver,
    Delimited,
    Accent,
    Array,
    EquationGroup,
    Chemistry,
    ProofTree,
    Style,
    Text,
    Error,
}

impl MathNodeKind {
    pub const fn tag(&self) -> NodeKindTag {
        match self {
            Self::Row(_) => NodeKindTag::Row,
            Self::Symbol(_) => NodeKindTag::Symbol,
            Self::Command(_) => NodeKindTag::Command,
            Self::Group(_) => NodeKindTag::Group,
            Self::Fraction { .. } => NodeKindTag::Fraction,
            Self::Binomial { .. } => NodeKindTag::Binomial,
            Self::Radical { .. } => NodeKindTag::Radical,
            Self::Scripts { .. } => NodeKindTag::Scripts,
            Self::Operator { .. } => NodeKindTag::Operator,
            Self::UnderOver { .. } => NodeKindTag::UnderOver,
            Self::Delimited { .. } => NodeKindTag::Delimited,
            Self::Accent { .. } => NodeKindTag::Accent,
            Self::Array { .. } => NodeKindTag::Array,
            Self::EquationGroup { .. } => NodeKindTag::EquationGroup,
            Self::Chemistry(_) => NodeKindTag::Chemistry,
            Self::ProofTree(_) => NodeKindTag::ProofTree,
            Self::Style { .. } => NodeKindTag::Style,
            Self::Text(_) => NodeKindTag::Text,
            Self::Error => NodeKindTag::Error,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MathNode {
    pub id: NodeId,
    pub kind: MathNodeKind,
    pub original_span: SourceSpan,
    pub expanded_span: Option<SourceSpan>,
    #[serde(default)]
    pub expansion_provenance: Vec<ExpansionProvenance>,
    pub parent: Option<NodeId>,
    #[serde(default)]
    pub children: Vec<NodeId>,
    #[serde(default)]
    pub skill_ids: Vec<String>,
    pub command_registry_link: Option<String>,
    pub pedagogical_grouping: PedagogicalGrouping,
    #[serde(default)]
    pub layout_region_ids: Vec<LayoutRegionId>,
}

impl MathNode {
    pub fn original_fragment<'a>(&self, tree: &'a MathTree) -> Option<&'a str> {
        self.original_span.checked_slice(&tree.original_source).ok()
    }

    pub fn expanded_fragment<'a>(&self, tree: &'a MathTree) -> Option<&'a str> {
        self.expanded_span?
            .checked_slice(&tree.expanded_source)
            .ok()
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct MathTree {
    pub original_source: String,
    pub expanded_source: String,
    pub root: NodeId,
    pub nodes: Vec<MathNode>,
}

impl MathTree {
    pub fn node(&self, id: NodeId) -> Option<&MathNode> {
        self.nodes.get(id.index()).filter(|node| node.id == id)
    }

    pub fn node_mut(&mut self, id: NodeId) -> Option<&mut MathNode> {
        self.nodes.get_mut(id.index()).filter(|node| node.id == id)
    }

    pub fn root(&self) -> &MathNode {
        // Parser construction guarantees a valid root.
        &self.nodes[self.root.index()]
    }

    pub fn ancestors(&self, id: NodeId) -> Ancestors<'_> {
        Ancestors {
            tree: self,
            next: self.node(id).and_then(|node| node.parent),
        }
    }

    pub fn descendants_preorder(&self, id: NodeId) -> Descendants<'_> {
        Descendants {
            tree: self,
            stack: vec![id],
        }
    }

    pub fn validate_links(&self) -> Result<(), TreeInvariantError> {
        if self.node(self.root).is_none() {
            return Err(TreeInvariantError::MissingRoot(self.root));
        }
        for (index, node) in self.nodes.iter().enumerate() {
            if node.id.index() != index {
                return Err(TreeInvariantError::NonDenseId {
                    expected: NodeId(u32::try_from(index).unwrap_or(u32::MAX)),
                    actual: node.id,
                });
            }
            for child in &node.children {
                let child_node = self.node(*child).ok_or(TreeInvariantError::MissingChild {
                    parent: node.id,
                    child: *child,
                })?;
                if child_node.parent != Some(node.id) {
                    return Err(TreeInvariantError::WrongParent {
                        child: *child,
                        expected: node.id,
                        actual: child_node.parent,
                    });
                }
            }
        }
        Ok(())
    }
}

pub struct Ancestors<'a> {
    tree: &'a MathTree,
    next: Option<NodeId>,
}

impl Iterator for Ancestors<'_> {
    type Item = NodeId;

    fn next(&mut self) -> Option<Self::Item> {
        let current = self.next?;
        self.next = self.tree.node(current).and_then(|node| node.parent);
        Some(current)
    }
}

pub struct Descendants<'a> {
    tree: &'a MathTree,
    stack: Vec<NodeId>,
}

impl Iterator for Descendants<'_> {
    type Item = NodeId;

    fn next(&mut self) -> Option<Self::Item> {
        let current = self.stack.pop()?;
        if let Some(node) = self.tree.node(current) {
            self.stack.extend(node.children.iter().rev());
        }
        Some(current)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TreeInvariantError {
    MissingRoot(NodeId),
    NonDenseId {
        expected: NodeId,
        actual: NodeId,
    },
    MissingChild {
        parent: NodeId,
        child: NodeId,
    },
    WrongParent {
        child: NodeId,
        expected: NodeId,
        actual: Option<NodeId>,
    },
}

impl std::fmt::Display for TreeInvariantError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(formatter, "invalid tutor AST link: {self:?}")
    }
}

impl std::error::Error for TreeInvariantError {}

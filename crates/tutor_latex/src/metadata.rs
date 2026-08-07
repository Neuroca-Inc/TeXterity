use serde::{Deserialize, Serialize};

use crate::{ExpansionProvenance, NodeId, NodeSelector, SourceSpan};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(transparent)]
pub struct DisplayItemId(pub u64);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum HoverRevealPolicy {
    #[default]
    Original,
    Expanded,
    OriginalAndExpanded,
}

/// Renderer-neutral tooltip material resolved from a tutor syntax node.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TooltipMetadata {
    pub display_name: String,
    pub explanation: String,
    pub original_fragment: String,
    pub expanded_fragment: Option<String>,
    pub original_macro_spelling: Option<String>,
    pub primitive_expansion: Option<String>,
    pub accessibility_label: String,
    pub reveal_policy: HoverRevealPolicy,
    #[serde(default)]
    pub provenance: Vec<ExpansionProvenance>,
}

/// Geometry-independent portion of a renderer hit region. The renderer adapter
/// combines this DTO with its own rectangles or paths.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct HitRegionMetadata {
    pub node_id: NodeId,
    pub depth: u16,
    pub pedagogical_priority: i16,
    pub original_span: SourceSpan,
    pub expanded_span: Option<SourceSpan>,
    pub tooltip: TooltipMetadata,
    #[serde(default)]
    pub display_item_ids: Vec<DisplayItemId>,
    pub decorative: bool,
}

/// Content-authored tooltip override resolved against the canonical tutor tree.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct NodeHintOverride {
    pub selector: NodeSelector,
    pub display_name: Option<String>,
    pub explanation: Option<String>,
    pub source_fragment_override: Option<String>,
    pub pedagogical_priority: Option<i16>,
}

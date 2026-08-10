use std::time::{Duration, Instant};

use egui::{Pos2, Rect};
use tutor_content::{Exercise, NodeHint};
use tutor_core::ExerciseId;
use tutor_latex::{
    MacroProfile, MacroProfiles, MathNodeKind, MathTree, NodeId, NodeSelector, parse,
    parse_with_profile,
};
use tutor_renderer_ratex::{FormulaLayout, MathStyle, RatexEguiRenderer, RegionRect};

use crate::AppResult;

/// One canonical source parsed and laid out through the production renderer.
#[derive(Debug)]
pub struct PreparedFormula {
    pub exercise_id: ExerciseId,
    pub tree: MathTree,
    pub layout: FormulaLayout,
}

impl PreparedFormula {
    pub fn prepare(renderer: &mut RatexEguiRenderer, exercise: &Exercise) -> AppResult<Self> {
        let profile = notation_profile(&exercise.notation_profile)?;
        let tree = parse_with_profile(&exercise.canonical_latex, &profile)?;
        let mut layout = renderer.layout(&tree, MathStyle::Display)?;
        apply_hint_overrides(&tree, &mut layout, &exercise.node_hint_overrides);
        Ok(Self {
            exercise_id: exercise.id.clone(),
            tree,
            layout,
        })
    }

    pub fn fragment(&self, node: NodeId) -> Option<&str> {
        self.layout
            .region(node)
            .map(|region| region.metadata.tooltip.original_fragment.as_str())
    }
}

pub(crate) fn notation_profile(id: &str) -> AppResult<MacroProfile> {
    MacroProfiles::builtin()
        .get(id)
        .cloned()
        .ok_or_else(|| crate::AppError::UnknownNotationProfile(id.to_owned()))
}

/// Prepare a command-reference example through its authored macro profile.
pub fn prepare_reference_layout(
    renderer: &mut RatexEguiRenderer,
    source: &str,
    profile_id: Option<&str>,
) -> AppResult<FormulaLayout> {
    let tree = if let Some(profile_id) = profile_id {
        let profile = notation_profile(profile_id)?;
        parse_with_profile(source, &profile)?
    } else {
        parse(source)?
    };
    renderer
        .layout(&tree, MathStyle::Display)
        .map_err(Into::into)
}

/// Resolve source-objective nodes to presentation-only geometry. Constructs
/// such as groups and environments own their rendered descendants. Invisible
/// spacing commands do not, so those are represented by the exact gap between
/// their nearest rendered siblings rather than by changing the TeX output.
pub(crate) fn objective_overlay_rects(
    tree: &MathTree,
    layout: &FormulaLayout,
    nodes: &[NodeId],
) -> Vec<RegionRect> {
    let mut overlays = Vec::new();
    for node_id in nodes {
        if let Some(region) = layout.region(*node_id) {
            overlays.push(region.bounds);
            continue;
        }
        let Some(node) = tree.node(*node_id) else {
            continue;
        };
        let Some(parent) = node.parent.and_then(|parent| tree.node(parent)) else {
            continue;
        };
        let Some(index) = parent.children.iter().position(|child| child == node_id) else {
            continue;
        };
        let previous = parent.children[..index]
            .iter()
            .rev()
            .find_map(|sibling| layout.region(*sibling).map(|region| region.bounds));
        let next = parent.children[index + 1..]
            .iter()
            .find_map(|sibling| layout.region(*sibling).map(|region| region.bounds));
        if let Some(gap) = objective_gap(previous, next) {
            overlays.push(gap);
        }
    }
    overlays.sort_by(|left, right| {
        left.min_y
            .total_cmp(&right.min_y)
            .then_with(|| left.min_x.total_cmp(&right.min_x))
            .then_with(|| left.max_y.total_cmp(&right.max_y))
            .then_with(|| left.max_x.total_cmp(&right.max_x))
    });
    overlays.dedup();
    overlays
}

fn objective_gap(previous: Option<RegionRect>, next: Option<RegionRect>) -> Option<RegionRect> {
    const MINIMUM_WIDTH_EM: f32 = 0.14;
    let (center, min_y, max_y, width) = match (previous, next) {
        (Some(previous), Some(next)) => {
            let left = previous.max_x;
            let right = next.min_x;
            (
                (left + right) * 0.5,
                previous.min_y.min(next.min_y),
                previous.max_y.max(next.max_y),
                (right - left).abs().max(MINIMUM_WIDTH_EM),
            )
        }
        (Some(previous), None) => (
            previous.max_x + MINIMUM_WIDTH_EM,
            previous.min_y,
            previous.max_y,
            MINIMUM_WIDTH_EM,
        ),
        (None, Some(next)) => (
            next.min_x - MINIMUM_WIDTH_EM,
            next.min_y,
            next.max_y,
            MINIMUM_WIDTH_EM,
        ),
        (None, None) => return None,
    };
    RegionRect::new(center - width * 0.5, min_y, center + width * 0.5, max_y)
}

fn apply_hint_overrides(tree: &MathTree, layout: &mut FormulaLayout, overrides: &[NodeHint]) {
    for authored in overrides {
        let Some(node_id) = resolve_authored_selector(tree, &authored.selector) else {
            continue;
        };
        let Some(region) = layout
            .hit_regions
            .iter_mut()
            .find(|region| region.node_id == node_id)
        else {
            continue;
        };
        if let Some(name) = &authored.display_name {
            region.metadata.tooltip.display_name.clone_from(name);
        }
        if let Some(explanation) = &authored.explanation {
            region.metadata.tooltip.explanation.clone_from(explanation);
        }
        if let Some(fragment) = &authored.source_fragment_override {
            region
                .metadata
                .tooltip
                .original_fragment
                .clone_from(fragment);
        }
        region.pedagogical_priority = authored.pedagogical_priority;
        region.metadata.pedagogical_priority = authored.pedagogical_priority;
    }
}

fn resolve_authored_selector(tree: &MathTree, source: &str) -> Option<NodeId> {
    if let Ok(selector) = NodeSelector::new(source) {
        return selector.resolve(tree).ok();
    }
    if source == "root.scripts.sup" {
        return tree.nodes.iter().find_map(|node| match node.kind {
            MathNodeKind::Scripts { sup, .. } => sup,
            _ => None,
        });
    }
    if source == "root.scripts.sub" {
        return tree.nodes.iter().find_map(|node| match node.kind {
            MathNodeKind::Scripts { sub, .. } => sub,
            _ => None,
        });
    }
    None
}

/// Persistent pointer and keyboard selection state for a formula viewport.
#[derive(Debug, Default)]
pub struct FormulaInteraction {
    hover_candidate: Option<NodeId>,
    hover_started: Option<Instant>,
    visible_node: Option<NodeId>,
    keyboard_index: Option<usize>,
}

impl FormulaInteraction {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    pub fn update_pointer(
        &mut self,
        layout: &FormulaLayout,
        pointer: Option<Pos2>,
        origin: Pos2,
        font_size: f32,
        shift: bool,
        delay: Duration,
    ) -> Option<NodeId> {
        let candidate = pointer
            .and_then(|point| layout.hit_test_points(point, origin, font_size, shift))
            .map(|region| region.node_id);
        if candidate != self.hover_candidate {
            let was_visible = self.visible_node.is_some();
            self.hover_candidate = candidate;
            self.hover_started = candidate.map(|_| Instant::now());
            self.visible_node = was_visible.then_some(candidate).flatten();
        }
        if candidate.is_some()
            && self
                .hover_started
                .is_some_and(|started| started.elapsed() >= delay)
        {
            self.visible_node = candidate;
        }
        if candidate.is_none() && self.keyboard_index.is_none() {
            self.visible_node = None;
        }
        self.selected(layout).map(|region| region.node_id)
    }

    pub fn navigate(&mut self, layout: &FormulaLayout, direction: i32) -> Option<NodeId> {
        if layout.keyboard_regions.is_empty() {
            self.keyboard_index = None;
            self.visible_node = None;
            return None;
        }
        let length = layout.keyboard_regions.len();
        let current = self
            .keyboard_index
            .unwrap_or(if direction < 0 { 0 } else { length - 1 });
        let next = if direction < 0 {
            current.checked_sub(1).unwrap_or(length - 1)
        } else {
            current.saturating_add(1) % length
        };
        self.keyboard_index = Some(next);
        self.visible_node = layout.keyboard_regions.get(next).copied();
        self.visible_node
    }

    pub fn selected<'a>(
        &self,
        layout: &'a FormulaLayout,
    ) -> Option<&'a tutor_renderer_ratex::HitRegion> {
        let keyboard = self
            .keyboard_index
            .and_then(|index| layout.keyboard_regions.get(index).copied());
        keyboard
            .or(self.visible_node)
            .and_then(|node| layout.region(node))
    }

    pub fn clear_keyboard(&mut self) {
        self.keyboard_index = None;
        self.visible_node = None;
    }

    pub fn highlighted_rects(
        &self,
        layout: &FormulaLayout,
        viewport: Rect,
        origin: Pos2,
        font_size: f32,
    ) -> Vec<Rect> {
        self.selected(layout)
            .into_iter()
            .flat_map(|region| region.rectangles.iter())
            .map(|rectangle| rectangle.to_points(origin, font_size).intersect(viewport))
            .filter(|rectangle| rectangle.is_positive())
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tutor_content::ContentCatalog;

    #[test]
    fn built_in_exponent_keeps_exact_authored_fragment() {
        let catalog = ContentCatalog::built_in().expect("content");
        let exercise = catalog
            .exercise(&"foundation.superscript.001".into())
            .expect("exercise");
        let mut renderer = RatexEguiRenderer::new();
        let formula = PreparedFormula::prepare(&mut renderer, exercise).expect("formula");
        let regions = formula
            .layout
            .hit_regions
            .iter()
            .map(|region| {
                (
                    region.node_id,
                    region.metadata.tooltip.original_fragment.clone(),
                    region.metadata.tooltip.display_name.clone(),
                )
            })
            .collect::<Vec<_>>();
        assert!(
            regions.iter().any(|(_, fragment, name)| {
                fragment == "^{2}" && name.to_lowercase().contains("superscript")
            }),
            "regions: {regions:?}"
        );
    }

    #[test]
    fn invisible_spacing_objective_gets_a_gap_overlay_without_changing_layout() {
        let tree = parse(r"x\quad y").expect("spacing formula");
        let mut renderer = RatexEguiRenderer::new();
        let layout = renderer
            .layout(&tree, MathStyle::Display)
            .expect("spacing layout");
        let node = NodeSelector::new(r"command:\quad#0")
            .expect("selector")
            .resolve(&tree)
            .expect("spacing command");
        assert!(layout.region(node).is_none(), "spacing has no painted ink");

        let overlays = objective_overlay_rects(&tree, &layout, &[node]);
        assert_eq!(overlays.len(), 1);
        assert!(overlays[0].width() > 0.0);
        assert!(overlays[0].height() > 0.0);
    }

    #[test]
    fn explicit_group_objective_uses_its_existing_rendered_bounds() {
        let tree = parse("{x+z}").expect("group formula");
        let mut renderer = RatexEguiRenderer::new();
        let layout = renderer
            .layout(&tree, MathStyle::Display)
            .expect("group layout");
        let node = NodeSelector::new("kind:group#0")
            .expect("selector")
            .resolve(&tree)
            .expect("group");
        let expected = layout.region(node).expect("group geometry").bounds;

        assert_eq!(
            objective_overlay_rects(&tree, &layout, &[node]),
            vec![expected]
        );
    }
}

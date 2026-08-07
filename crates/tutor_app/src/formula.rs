use std::time::{Duration, Instant};

use egui::{Pos2, Rect};
use tutor_content::{Exercise, NodeHint};
use tutor_core::ExerciseId;
use tutor_latex::{
    MacroProfile, MacroProfiles, MathNodeKind, MathTree, NodeId, NodeSelector, parse,
    parse_with_profile,
};
use tutor_renderer_ratex::{FormulaLayout, MathStyle, RatexEguiRenderer};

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
}

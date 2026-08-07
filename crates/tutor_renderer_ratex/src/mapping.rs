use std::collections::BTreeSet;

use ratex_layout::LayoutOptions;
use ratex_types::display_item::{DisplayItem, DisplayList};
use tutor_latex::{
    CapabilityRegistry, CapabilityReport, DisplayItemId, HoverRevealPolicy, MathNode, MathNodeKind,
    MathTree, PedagogicalGrouping, TooltipMetadata,
};

use crate::geometry;
use crate::model::{
    DisplayItemMapping, FormulaBacking, FormulaLayout, FormulaMetrics, MathStyle,
    PedagogicalRegion, RenderError, RenderVersionManifest,
};
use crate::tag_transport;

pub(crate) fn layout_tree(
    tree: &MathTree,
    style: MathStyle,
    capabilities: &CapabilityRegistry,
) -> Result<FormulaLayout, RenderError> {
    let regions = tree_regions(tree)?;
    let report = capability_report(tree, capabilities);
    layout_source(
        &tree.original_source,
        &tree.expanded_source,
        &regions,
        style,
        report,
    )
}

pub(crate) fn layout_source(
    original_source: &str,
    expanded_source: &str,
    regions: &[PedagogicalRegion],
    style: MathStyle,
    capability_report: CapabilityReport,
) -> Result<FormulaLayout, RenderError> {
    geometry::validate_regions(original_source, expanded_source, regions)?;
    let canonical = parse_layout(expanded_source, style)?;
    geometry::validate_display_list(&canonical)?;

    let ownership = tag_transport::map_display_items(expanded_source, style, &canonical, regions)?;
    let item_rectangles = canonical
        .items
        .iter()
        .map(geometry::item_bounds)
        .collect::<Vec<_>>();
    let (hit_regions, keyboard_regions) =
        geometry::build_hit_regions(regions, &ownership, &item_rectangles)?;

    let item_mappings = ownership
        .into_iter()
        .enumerate()
        .map(|(index, node_id)| {
            // Unowned rules and geometric paths can be structural decoration
            // (fraction bars, delimiter pieces, and similar layout ink).
            // A visible glyph is never decoration: failing to transport its
            // tutor node identity must remain visible to the release gate.
            let decorative = node_id.is_none()
                && !matches!(canonical.items[index], DisplayItem::GlyphPath { .. });
            Ok(DisplayItemMapping {
                display_item_id: DisplayItemId(u64::try_from(index).map_err(|_| {
                    RenderError::InvalidRegion("display item identity overflow".to_owned())
                })?),
                display_item_index: u32::try_from(index)
                    .map_err(|_| RenderError::InvalidRegion("too many display items".to_owned()))?,
                node_id,
                decorative,
            })
        })
        .collect::<Result<Vec<_>, RenderError>>()?;

    let metrics = FormulaMetrics {
        width_em: canonical.width as f32,
        height_em: canonical.height as f32,
        depth_em: canonical.depth as f32,
        baseline_em: canonical.height as f32,
    };
    if !metrics.bounds().is_finite() {
        return Err(RenderError::NonFiniteGeometry(
            "formula metrics are not finite".to_owned(),
        ));
    }

    Ok(FormulaLayout {
        source: original_source.to_owned(),
        expanded_source: expanded_source.to_owned(),
        metrics,
        hit_regions,
        item_mappings,
        keyboard_regions,
        capability_report,
        version_manifest: RenderVersionManifest::default(),
        backing: FormulaBacking {
            display_list: canonical,
        },
    })
}

fn capability_report(tree: &MathTree, capabilities: &CapabilityRegistry) -> CapabilityReport {
    let command_names = tree
        .nodes
        .iter()
        .filter_map(|node| match &node.kind {
            MathNodeKind::Command(command) => Some(command.name.as_str()),
            _ => node.command_registry_link.as_deref(),
        })
        .collect::<BTreeSet<_>>();
    capabilities.report_for(command_names, None)
}

fn tree_regions(tree: &MathTree) -> Result<Vec<PedagogicalRegion>, RenderError> {
    tree.validate_links()
        .map_err(|error| RenderError::InvalidRegion(error.to_string()))?;
    let mut regions = Vec::with_capacity(tree.nodes.len());
    for node in &tree.nodes {
        let Some(mut render_span) = node.expanded_span.or_else(|| {
            (tree.original_source == tree.expanded_source).then_some(node.original_span)
        }) else {
            continue;
        };
        if render_span.is_empty() {
            continue;
        }
        // Script-fragment tutor nodes intentionally include the marker in the
        // exact teaching span (`^{2}`).  A leading `^`/`_` is not a standalone
        // TeX atom, so carry identity through its parse-safe child ink span.
        if tree
            .expanded_source
            .get(render_span.start..render_span.end)
            .is_some_and(|fragment| fragment.starts_with(['^', '_']))
            && let MathNodeKind::Group(child) = &node.kind
            && let Some(child_span) = tree.node(*child).and_then(|child| child.expanded_span)
        {
            render_span = child_span;
        }
        // mhchem script leaves retain the exact teaching span (`^{2+}`), but
        // ownership is transported through the parse-safe script body so the
        // scoped color tag cannot change attachment to the chemical species.
        if let MathNodeKind::Text(fragment) = &node.kind
            && (fragment.starts_with("^{") || fragment.starts_with("_{"))
            && fragment.ends_with('}')
            && render_span.len() > 3
        {
            render_span = tutor_latex::SourceSpan::new(render_span.start + 2, render_span.end - 1);
        } else if let MathNodeKind::Text(fragment) = &node.kind
            && fragment.starts_with(['^', '_'])
            && render_span.len() > 1
        {
            render_span = tutor_latex::SourceSpan::new(render_span.start + 1, render_span.end);
        }
        if let MathNodeKind::Text(fragment) = &node.kind
            && matches!(
                fragment.as_str(),
                "+" | "-" | "=" | "->" | "<-" | "<=>" | "<->"
            )
        {
            while render_span.start > 0
                && tree.expanded_source[..render_span.start]
                    .chars()
                    .next_back()
                    .is_some_and(char::is_whitespace)
            {
                render_span.start -= 1;
            }
            while render_span.end < tree.expanded_source.len()
                && tree.expanded_source[render_span.end..]
                    .chars()
                    .next()
                    .is_some_and(char::is_whitespace)
            {
                render_span.end += 1;
            }
        }
        if let MathNodeKind::Text(fragment) = &node.kind
            && fragment.chars().all(|ch| ch.is_ascii_digit())
            && render_span.start > 0
            && tree.expanded_source[..render_span.start]
                .chars()
                .next_back()
                .is_some_and(char::is_whitespace)
        {
            render_span.start -= 1;
        }
        let depth = tree.ancestors(node.id).count();
        regions.push(PedagogicalRegion {
            node_id: node.id,
            source_span: node.original_span,
            render_span,
            expanded_span: node.expanded_span,
            parent: node.parent,
            depth: u16::try_from(depth).unwrap_or(u16::MAX),
            pedagogical_priority: match node.pedagogical_grouping {
                PedagogicalGrouping::PreferSelf => 20,
                PedagogicalGrouping::Atomic => 10,
                PedagogicalGrouping::Inherit => 0,
                PedagogicalGrouping::EnclosingConstruct => -5,
                PedagogicalGrouping::PreferChildren => -10,
            },
            keyboard_focusable: true,
            tooltip: tooltip_for_node(tree, node),
        });
    }
    Ok(regions)
}

fn tooltip_for_node(tree: &MathTree, node: &MathNode) -> TooltipMetadata {
    let original_fragment = node.original_fragment(tree).unwrap_or_default().to_owned();
    let expanded_fragment = node
        .expanded_fragment(tree)
        .filter(|expanded| *expanded != original_fragment)
        .map(str::to_owned);
    let display_name = match &node.kind {
        MathNodeKind::Scripts { .. } => "scripted expression",
        MathNodeKind::Group(_) if original_fragment.starts_with('^') => "superscript",
        MathNodeKind::Group(_) if original_fragment.starts_with('_') => "subscript",
        MathNodeKind::Fraction { .. } => "fraction",
        MathNodeKind::Radical { .. } => "radical",
        MathNodeKind::Operator { .. } => "operator",
        MathNodeKind::Chemistry(_) => "chemistry or units",
        MathNodeKind::ProofTree(_) => "proof tree",
        MathNodeKind::Array { .. } | MathNodeKind::EquationGroup { .. } => "equation layout",
        MathNodeKind::Symbol(_) => "symbol",
        MathNodeKind::Command(_) => "command",
        MathNodeKind::Text(_) => "text",
        _ => "mathematical construct",
    }
    .to_owned();
    TooltipMetadata {
        explanation: format!("This source fragment is a {display_name}."),
        accessibility_label: format!("{display_name}: {original_fragment}"),
        original_macro_spelling: node
            .command_registry_link
            .as_ref()
            .map(|_| original_fragment.clone()),
        primitive_expansion: expanded_fragment.clone(),
        reveal_policy: if expanded_fragment.is_some() {
            HoverRevealPolicy::OriginalAndExpanded
        } else {
            HoverRevealPolicy::Original
        },
        provenance: node.expansion_provenance.clone(),
        display_name,
        original_fragment,
        expanded_fragment,
    }
}

pub(crate) fn parse_layout(source: &str, style: MathStyle) -> Result<DisplayList, RenderError> {
    // Parser::new is intentional: the convenience `parse` function trims and
    // strips outer delimiters, making locations relative to another string.
    let mut parser = ratex_parser::Parser::new(source);
    install_curriculum_macros(&mut parser);
    let ast = parser
        .parse()
        .map_err(|error| RenderError::Parse(error.to_string()))?;
    let options = LayoutOptions {
        style: match style {
            MathStyle::Display => ratex_types::math_style::MathStyle::Display,
            MathStyle::Text => ratex_types::math_style::MathStyle::Text,
            MathStyle::Script => ratex_types::math_style::MathStyle::Script,
            MathStyle::ScriptScript => ratex_types::math_style::MathStyle::ScriptScript,
        },
        ..LayoutOptions::default()
    };
    let root = ratex_layout::layout(&ast, &options);
    Ok(ratex_layout::to_display_list(&root))
}

fn install_curriculum_macros(parser: &mut ratex_parser::Parser<'_>) {
    // Keep these byte-for-byte aligned with tutor_latex's versioned profiles.
    for (name, expansion) in [
        (r"\bra", r"\left\langle #1 \right|"),
        (r"\ket", r"\left| #1 \right\rangle"),
        (r"\braket", r"\left\langle #1 \right\rangle"),
        (r"\expect", r"\left\langle #1 \right\rangle"),
        (r"\commutator", r"\left[ #1, #2 \right]"),
    ] {
        parser.gullet.set_text_macro(name, expansion);
    }
}

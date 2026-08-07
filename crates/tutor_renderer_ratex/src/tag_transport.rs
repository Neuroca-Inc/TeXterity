use std::collections::HashMap;

use ratex_types::display_item::{DisplayItem, DisplayList};
use tutor_latex::NodeId;

use crate::mapping::parse_layout;
use crate::mhchem_transport;
use crate::model::{MathStyle, PedagogicalRegion, RenderError};

const GEOMETRY_EPSILON: f64 = 1.0e-9;

#[derive(Clone, Copy)]
enum TagWrapper {
    HtmlStyle,
    HtmlStyleAtomGroup,
    MhchemColorGroup,
}

/// Map canonical display items through a second, geometry-identical tagged
/// layout.  Colors are transport IDs only; the canonical list remains the one
/// stored and painted.
pub(crate) fn map_display_items(
    source: &str,
    style: MathStyle,
    canonical: &DisplayList,
    regions: &[PedagogicalRegion],
) -> Result<Vec<Option<NodeId>>, RenderError> {
    let mut owners = vec![None; canonical.items.len()];
    if regions.is_empty() || canonical.items.is_empty() {
        return Ok(owners);
    }

    // `htmlStyle` is math-class transparent in RaTeX 0.1.14.  `textcolor`
    // must not be substituted here: its Color node changes operator spacing.
    if let Ok((tagged_source, tags)) = instrument_source(source, regions)
        && let Ok(tagged) = parse_layout(&tagged_source, style)
        && geometry_parity(canonical, &tagged).is_ok()
    {
        apply_tags(canonical, &tagged, &tags, &mut owners, false);
    }

    // Raw arguments (notably portions of mhchem) cannot always admit nested
    // commands. Probe each node independently, still requiring parity. Deep
    // and small spans go first so ancestors never steal direct ownership.
    let mut order = (0..regions.len()).collect::<Vec<_>>();
    order.sort_by_key(|&index| {
        let region = &regions[index];
        let exact_span = region.expanded_span.unwrap_or(region.render_span);
        let is_unit_division = source
            .get(exact_span.start..exact_span.end)
            .is_some_and(|fragment| fragment.trim() == "//");
        let is_unit_power = mhchem_transport::is_unit_power_fragment(source, exact_span);
        (
            std::cmp::Reverse(region.depth),
            std::cmp::Reverse(is_unit_power),
            is_unit_division,
            region.render_span.len(),
            std::cmp::Reverse(region.pedagogical_priority),
            region.node_id,
        )
    });
    for index in order {
        let region = &regions[index];
        let has_owned_descendant = owners
            .iter()
            .flatten()
            .any(|owner| is_descendant_of(*owner, region.node_id, regions));
        let wrappers: &[TagWrapper] =
            if mhchem_transport::is_argument_span(source, region.render_span) {
                &[TagWrapper::MhchemColorGroup]
            } else {
                &[TagWrapper::HtmlStyle, TagWrapper::HtmlStyleAtomGroup]
            };
        for wrapper in wrappers {
            let (tagged_source, tags) =
                instrument_source_with(source, std::slice::from_ref(region), *wrapper)?;
            let Ok(tagged) = parse_layout(&tagged_source, style) else {
                continue;
            };
            if geometry_parity(canonical, &tagged).is_err() {
                continue;
            }
            apply_tags(canonical, &tagged, &tags, &mut owners, true);
            if owners.contains(&Some(region.node_id)) {
                break;
            }
        }

        // A wrapper around the italic base of a scripted atom changes italic
        // correction even when its visible geometry is otherwise unchanged.
        // Carry the base identity on the complete parent atom and mask the
        // parent's other direct children with their own tags. This preserves
        // the original script attachment while leaving the base as the only
        // ink that inherits the requested identity.
        if !owners.contains(&Some(region.node_id)) && !has_owned_descendant {
            for wrapper in [TagWrapper::HtmlStyle, TagWrapper::HtmlStyleAtomGroup] {
                let Some((tagged_source, tags)) =
                    instrument_through_parent(source, region, regions, wrapper)
                else {
                    continue;
                };
                let Ok(tagged) = parse_layout(&tagged_source, style) else {
                    continue;
                };
                if geometry_parity(canonical, &tagged).is_err() {
                    continue;
                }
                apply_target_tag(canonical, &tagged, &tags, &mut owners, region.node_id);
                if owners.contains(&Some(region.node_id)) {
                    break;
                }
            }
        }

        // mhchem rewrites its raw argument to ordinary TeX before layout.
        // When a raw token cannot carry a transparent command itself (for
        // example a reaction coefficient or a `//` unit quotient), repeat
        // that public lowering and tag the corresponding lowered fragment.
        // The tagged result is accepted only when its complete display-list
        // geometry is identical to the canonical `\ce`/`\pu` layout.
        if !owners.contains(&Some(region.node_id))
            && let Some((tagged_source, tags)) = instrument_texified_mhchem(source, region)
            && let Ok(tagged) = parse_layout(&tagged_source, style)
            && geometry_parity(canonical, &tagged).is_ok()
        {
            apply_tags(canonical, &tagged, &tags, &mut owners, true);
        }
    }
    Ok(owners)
}

fn instrument_source(
    source: &str,
    regions: &[PedagogicalRegion],
) -> Result<(String, HashMap<[u8; 3], NodeId>), RenderError> {
    instrument_source_with(source, regions, TagWrapper::HtmlStyle)
}

fn instrument_source_with(
    source: &str,
    regions: &[PedagogicalRegion],
    wrapper: TagWrapper,
) -> Result<(String, HashMap<[u8; 3], NodeId>), RenderError> {
    #[derive(Clone, Copy)]
    struct TaggedSpan {
        start: usize,
        end: usize,
        depth: u16,
        tag: u32,
        script_atom: bool,
    }

    let mut spans = Vec::with_capacity(regions.len());
    let mut tags = HashMap::with_capacity(regions.len());
    for (index, region) in regions.iter().enumerate() {
        let tag = u32::try_from(index + 1)
            .map_err(|_| RenderError::InvalidRegion("tag index overflow".to_owned()))?;
        tags.insert(tag_bytes(tag), region.node_id);
        spans.push(TaggedSpan {
            start: region.render_span.start,
            end: region.render_span.end,
            depth: region.depth,
            tag,
            script_atom: source
                .get(..region.render_span.start)
                .and_then(|prefix| prefix.chars().rev().find(|ch| !ch.is_whitespace()))
                .is_some_and(|ch| matches!(ch, '^' | '_')),
        });
    }

    let mut opens: HashMap<usize, Vec<TaggedSpan>> = HashMap::new();
    let mut closes: HashMap<usize, Vec<TaggedSpan>> = HashMap::new();
    for span in spans {
        opens.entry(span.start).or_default().push(span);
        closes.entry(span.end).or_default().push(span);
    }
    for values in opens.values_mut() {
        values.sort_by_key(|span| (std::cmp::Reverse(span.end), span.depth, span.tag));
    }
    for values in closes.values_mut() {
        values.sort_by_key(|span| {
            (
                std::cmp::Reverse(span.start),
                std::cmp::Reverse(span.depth),
                std::cmp::Reverse(span.tag),
            )
        });
    }

    let mut output = String::with_capacity(
        source
            .len()
            .saturating_add(regions.len().saturating_mul(31)),
    );
    for boundary in source
        .char_indices()
        .map(|(index, _)| index)
        .chain(std::iter::once(source.len()))
    {
        if let Some(values) = closes.get(&boundary) {
            for span in values {
                output.push('}');
                if matches!(wrapper, TagWrapper::HtmlStyleAtomGroup)
                    || (matches!(wrapper, TagWrapper::HtmlStyle) && span.script_atom)
                {
                    output.push('}');
                }
            }
        }
        if let Some(values) = opens.get(&boundary) {
            for span in values {
                use std::fmt::Write as _;
                match wrapper {
                    TagWrapper::HtmlStyle | TagWrapper::HtmlStyleAtomGroup => {
                        if matches!(wrapper, TagWrapper::HtmlStyleAtomGroup) || span.script_atom {
                            output.push('{');
                        }
                        write!(output, "\\htmlStyle{{color:#{:06X};}}{{", span.tag)
                    }
                    TagWrapper::MhchemColorGroup => {
                        write!(output, "\\color{{#{:06X}}}{{", span.tag)
                    }
                }
                .map_err(|error| RenderError::InvalidRegion(error.to_string()))?;
            }
        }
        if boundary < source.len() {
            let ch = source[boundary..]
                .chars()
                .next()
                .ok_or_else(|| RenderError::InvalidRegion("invalid UTF-8 boundary".to_owned()))?;
            output.push(ch);
        }
    }
    Ok((output, tags))
}

fn instrument_through_parent(
    source: &str,
    target: &PedagogicalRegion,
    regions: &[PedagogicalRegion],
    wrapper: TagWrapper,
) -> Option<(String, HashMap<[u8; 3], NodeId>)> {
    let mut ancestor_id = target.parent?;
    let mut remaining = regions.len();
    let (parent_id, parent) = loop {
        if remaining == 0 {
            return None;
        }
        remaining -= 1;
        let ancestor = regions
            .iter()
            .find(|region| region.node_id == ancestor_id)?;
        let contains_target = ancestor.render_span.start <= target.render_span.start
            && ancestor.render_span.end >= target.render_span.end
            && ancestor.render_span != target.render_span;
        let parse_safe_carrier = contains_target
            && (ancestor.render_span.start == target.render_span.start
                || source
                    .get(ancestor.render_span.start..ancestor.render_span.end)
                    .is_some_and(|fragment| fragment.starts_with('\\')));
        if parse_safe_carrier {
            break (ancestor_id, ancestor);
        }
        ancestor_id = ancestor.parent?;
    };
    let mut carrier = parent.clone();
    carrier.node_id = target.node_id;
    let mut probes = vec![carrier];
    probes.extend(
        regions
            .iter()
            .filter(|region| {
                region.node_id != target.node_id
                    && is_descendant_of(region.node_id, parent_id, regions)
                    && !is_descendant_of(region.node_id, target.node_id, regions)
                    && !regions
                        .iter()
                        .any(|candidate| candidate.parent == Some(region.node_id))
            })
            .cloned(),
    );
    instrument_source_with(source, &probes, wrapper).ok()
}

fn is_descendant_of(
    mut node_id: NodeId,
    ancestor_id: NodeId,
    regions: &[PedagogicalRegion],
) -> bool {
    let mut remaining = regions.len();
    while remaining > 0 {
        remaining -= 1;
        let Some(parent) = regions
            .iter()
            .find(|region| region.node_id == node_id)
            .and_then(|region| region.parent)
        else {
            return false;
        };
        if parent == ancestor_id {
            return true;
        }
        node_id = parent;
    }
    false
}

fn instrument_texified_mhchem(
    source: &str,
    region: &PedagogicalRegion,
) -> Option<(String, HashMap<[u8; 3], NodeId>)> {
    let lowered = mhchem_transport::lower_target(source, region)?;
    let mut transport_region = region.clone();
    transport_region.render_span = lowered.span;
    instrument_source_with(
        &lowered.source,
        std::slice::from_ref(&transport_region),
        TagWrapper::HtmlStyle,
    )
    .ok()
}

const fn tag_bytes(tag: u32) -> [u8; 3] {
    [
        ((tag >> 16) & 0xff) as u8,
        ((tag >> 8) & 0xff) as u8,
        (tag & 0xff) as u8,
    ]
}

fn item_tag(item: &DisplayItem) -> [u8; 3] {
    let color = match item {
        DisplayItem::GlyphPath { color, .. }
        | DisplayItem::Line { color, .. }
        | DisplayItem::Rect { color, .. }
        | DisplayItem::Path { color, .. } => color,
    };
    let byte = |component: f32| (component.clamp(0.0, 1.0) * 255.0).round() as u8;
    [byte(color.r), byte(color.g), byte(color.b)]
}

fn apply_tags(
    canonical: &DisplayList,
    tagged: &DisplayList,
    tags: &HashMap<[u8; 3], NodeId>,
    owners: &mut [Option<NodeId>],
    only_empty: bool,
) {
    for ((owner, canonical_item), tagged_item) in
        owners.iter_mut().zip(&canonical.items).zip(&tagged.items)
    {
        if only_empty && owner.is_some() {
            continue;
        }
        let transported_tag = item_tag(tagged_item);
        // A matching author color in the canonical item is ambiguous. Treat
        // it as decorative rather than inventing semantic ownership.
        if transported_tag != item_tag(canonical_item)
            && let Some(node_id) = tags.get(&transported_tag)
        {
            *owner = Some(*node_id);
        }
    }
}

fn apply_target_tag(
    canonical: &DisplayList,
    tagged: &DisplayList,
    tags: &HashMap<[u8; 3], NodeId>,
    owners: &mut [Option<NodeId>],
    target: NodeId,
) {
    for ((owner, canonical_item), tagged_item) in
        owners.iter_mut().zip(&canonical.items).zip(&tagged.items)
    {
        let transported_tag = item_tag(tagged_item);
        if transported_tag != item_tag(canonical_item)
            && tags.get(&transported_tag) == Some(&target)
        {
            *owner = Some(target);
        }
    }
}

fn geometry_parity(canonical: &DisplayList, tagged: &DisplayList) -> Result<(), RenderError> {
    for (name, left, right) in [
        ("width", canonical.width, tagged.width),
        ("height", canonical.height, tagged.height),
        ("depth", canonical.depth, tagged.depth),
    ] {
        if !near(left, right) {
            return Err(RenderError::GeometryParity(format!(
                "formula {name} changed from {left:.12} to {right:.12}"
            )));
        }
    }
    if canonical.items.len() != tagged.items.len() {
        return Err(RenderError::GeometryParity(format!(
            "display item count changed from {} to {}",
            canonical.items.len(),
            tagged.items.len()
        )));
    }
    for (index, (left, right)) in canonical.items.iter().zip(&tagged.items).enumerate() {
        if !item_geometry_equal(left, right) {
            return Err(RenderError::GeometryParity(format!(
                "display item {index} changed geometry or kind"
            )));
        }
    }
    Ok(())
}

fn item_geometry_equal(left: &DisplayItem, right: &DisplayItem) -> bool {
    match (left, right) {
        (
            DisplayItem::GlyphPath {
                x: ax,
                y: ay,
                scale: ascale,
                font: afont,
                char_code: achar,
                ..
            },
            DisplayItem::GlyphPath {
                x: bx,
                y: by,
                scale: bscale,
                font: bfont,
                char_code: bchar,
                ..
            },
        ) => {
            near(*ax, *bx)
                && near(*ay, *by)
                && near(*ascale, *bscale)
                && afont == bfont
                && achar == bchar
        }
        (
            DisplayItem::Line {
                x: ax,
                y: ay,
                width: aw,
                thickness: at,
                dashed: ad,
                ..
            },
            DisplayItem::Line {
                x: bx,
                y: by,
                width: bw,
                thickness: bt,
                dashed: bd,
                ..
            },
        ) => near(*ax, *bx) && near(*ay, *by) && near(*aw, *bw) && near(*at, *bt) && ad == bd,
        (
            DisplayItem::Rect {
                x: ax,
                y: ay,
                width: aw,
                height: ah,
                ..
            },
            DisplayItem::Rect {
                x: bx,
                y: by,
                width: bw,
                height: bh,
                ..
            },
        ) => near(*ax, *bx) && near(*ay, *by) && near(*aw, *bw) && near(*ah, *bh),
        (
            DisplayItem::Path {
                x: ax,
                y: ay,
                commands: ac,
                fill: af,
                ..
            },
            DisplayItem::Path {
                x: bx,
                y: by,
                commands: bc,
                fill: bf,
                ..
            },
        ) => near(*ax, *bx) && near(*ay, *by) && ac == bc && af == bf,
        _ => false,
    }
}

fn near(left: f64, right: f64) -> bool {
    (left - right).abs() <= GEOMETRY_EPSILON
}

#[cfg(test)]
mod tests {
    use super::*;
    use tutor_latex::SourceSpan;

    #[test]
    fn html_style_tag_is_geometry_transparent_for_large_operator() {
        let source = r"\sum_{n=1}^{10} n";
        let canonical = parse_layout(source, MathStyle::Display).unwrap();
        let region = PedagogicalRegion {
            node_id: NodeId(1),
            source_span: SourceSpan::new(0, source.len()),
            render_span: SourceSpan::new(0, source.len()),
            expanded_span: Some(SourceSpan::new(0, source.len())),
            parent: None,
            depth: 0,
            pedagogical_priority: 0,
            keyboard_focusable: true,
            tooltip: tutor_latex::TooltipMetadata::default(),
        };
        let (instrumented, _) = instrument_source(source, &[region]).unwrap();
        let tagged = parse_layout(&instrumented, MathStyle::Display).unwrap();
        geometry_parity(&canonical, &tagged).unwrap();
    }

    #[test]
    fn physical_unit_base_and_power_transport_separately() {
        let source = r"\pu{6 m s-1}";
        let make = |node_id, start, end| PedagogicalRegion {
            node_id: NodeId(node_id),
            source_span: SourceSpan::new(start, end),
            render_span: SourceSpan::new(start, end),
            expanded_span: Some(SourceSpan::new(start, end)),
            parent: None,
            depth: 1,
            pedagogical_priority: 0,
            keyboard_focusable: true,
            tooltip: tutor_latex::TooltipMetadata::default(),
        };
        let regions = [make(1, 8, 9), make(2, 9, 11)];
        let canonical = parse_layout(source, MathStyle::Display).unwrap();
        let owners = map_display_items(source, MathStyle::Display, &canonical, &regions).unwrap();
        assert!(owners.contains(&Some(NodeId(1))), "unit base: {owners:?}");
        assert!(owners.contains(&Some(NodeId(2))), "unit power: {owners:?}");
    }
}

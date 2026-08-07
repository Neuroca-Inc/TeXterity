use std::collections::{HashMap, HashSet};

use ratex_font::{FontId, get_char_metrics};
use ratex_types::display_item::{DisplayItem, DisplayList};
use ratex_types::path_command::PathCommand;
use tutor_latex::{DisplayItemId, HitRegionMetadata, NodeId};

use crate::model::{HitRegion, PedagogicalRegion, RegionRect, RenderError};

const MAX_TAGS: usize = 0x00ff_fffe;

pub(crate) fn validate_regions(
    original_source: &str,
    expanded_source: &str,
    regions: &[PedagogicalRegion],
) -> Result<(), RenderError> {
    if regions.len() > MAX_TAGS {
        return Err(RenderError::InvalidRegion(format!(
            "{} regions exceed the 24-bit tag space",
            regions.len()
        )));
    }
    let mut ids = HashSet::with_capacity(regions.len());
    for region in regions {
        region
            .source_span
            .checked_slice(original_source)
            .map_err(|error| RenderError::InvalidRegion(error.to_string()))?;
        region
            .render_span
            .checked_slice(expanded_source)
            .map_err(|error| RenderError::InvalidRegion(error.to_string()))?;
        if region.render_span.is_empty() {
            return Err(RenderError::InvalidRegion(format!(
                "node {:?} has an empty render span",
                region.node_id
            )));
        }
        if !ids.insert(region.node_id) {
            return Err(RenderError::InvalidRegion(format!(
                "node {:?} has more than one region record",
                region.node_id
            )));
        }
    }

    for (index, left) in regions.iter().enumerate() {
        for right in &regions[index + 1..] {
            let a = left.render_span;
            let b = right.render_span;
            if a.intersects(b) && !a.contains(b) && !b.contains(a) {
                let overlap = tutor_latex::SourceSpan::new(a.start.max(b.start), a.end.min(b.end));
                if overlap
                    .checked_slice(expanded_source)
                    .is_ok_and(|fragment| fragment.chars().all(char::is_whitespace))
                {
                    continue;
                }
                return Err(RenderError::InvalidRegion(format!(
                    "crossing expanded spans {}..{} and {}..{}",
                    a.start, a.end, b.start, b.end
                )));
            }
        }
    }
    Ok(())
}

pub(crate) fn validate_display_list(list: &DisplayList) -> Result<(), RenderError> {
    for (name, value) in [
        ("width", list.width),
        ("height", list.height),
        ("depth", list.depth),
    ] {
        finite_nonnegative(name, value)?;
    }
    for (index, item) in list.items.iter().enumerate() {
        let fail = |detail: &str| {
            RenderError::NonFiniteGeometry(format!("display item {index}: {detail}"))
        };
        match item {
            DisplayItem::GlyphPath {
                x, y, scale, color, ..
            } => {
                if !x.is_finite() || !y.is_finite() || !scale.is_finite() || *scale <= 0.0 {
                    return Err(fail("invalid glyph geometry"));
                }
                validate_color(color).map_err(|()| fail("invalid glyph color"))?;
            }
            DisplayItem::Line {
                x,
                y,
                width,
                thickness,
                color,
                ..
            } => {
                if !x.is_finite()
                    || !y.is_finite()
                    || !width.is_finite()
                    || *width < 0.0
                    || !thickness.is_finite()
                    || *thickness < 0.0
                {
                    return Err(fail("invalid line geometry"));
                }
                validate_color(color).map_err(|()| fail("invalid line color"))?;
            }
            DisplayItem::Rect {
                x,
                y,
                width,
                height,
                color,
            } => {
                if !x.is_finite()
                    || !y.is_finite()
                    || !width.is_finite()
                    || *width < 0.0
                    || !height.is_finite()
                    || *height < 0.0
                {
                    return Err(fail("invalid rectangle geometry"));
                }
                validate_color(color).map_err(|()| fail("invalid rectangle color"))?;
            }
            DisplayItem::Path {
                x,
                y,
                commands,
                color,
                ..
            } => {
                if !x.is_finite() || !y.is_finite() || !path_is_finite(commands) {
                    return Err(fail("invalid path geometry"));
                }
                validate_color(color).map_err(|()| fail("invalid path color"))?;
            }
        }
    }
    Ok(())
}

fn finite_nonnegative(name: &str, value: f64) -> Result<(), RenderError> {
    if value.is_finite() && value >= 0.0 {
        Ok(())
    } else {
        Err(RenderError::NonFiniteGeometry(format!(
            "formula {name} is invalid"
        )))
    }
}

fn validate_color(color: &ratex_types::color::Color) -> Result<(), ()> {
    [color.r, color.g, color.b, color.a]
        .iter()
        .all(|value| value.is_finite())
        .then_some(())
        .ok_or(())
}

fn path_is_finite(commands: &[PathCommand]) -> bool {
    commands.iter().all(|command| match command {
        PathCommand::MoveTo { x, y } | PathCommand::LineTo { x, y } => {
            x.is_finite() && y.is_finite()
        }
        PathCommand::CubicTo {
            x1,
            y1,
            x2,
            y2,
            x,
            y,
        } => [x1, y1, x2, y2, x, y].iter().all(|value| value.is_finite()),
        PathCommand::QuadTo { x1, y1, x, y } => {
            [x1, y1, x, y].iter().all(|value| value.is_finite())
        }
        PathCommand::Close => true,
    })
}

pub(crate) fn item_bounds(item: &DisplayItem) -> Option<RegionRect> {
    match item {
        DisplayItem::GlyphPath {
            x,
            y,
            scale,
            font,
            char_code,
            ..
        } => {
            let font_id = FontId::parse(font).unwrap_or(FontId::MainRegular);
            let metrics = get_char_metrics(font_id, *char_code)?;
            RegionRect::new(
                *x as f32,
                (y - metrics.height * scale) as f32,
                (x + metrics.width * scale) as f32,
                (y + metrics.depth * scale) as f32,
            )
        }
        DisplayItem::Line {
            x,
            y,
            width,
            thickness,
            ..
        } => RegionRect::new(
            *x as f32,
            (y - thickness / 2.0) as f32,
            (x + width) as f32,
            (y + thickness / 2.0) as f32,
        ),
        DisplayItem::Rect {
            x,
            y,
            width,
            height,
            ..
        } => RegionRect::new(
            *x as f32,
            *y as f32,
            (x + width) as f32,
            (y + height) as f32,
        ),
        DisplayItem::Path { x, y, commands, .. } => path_bounds(*x, *y, commands),
    }
}

fn path_bounds(origin_x: f64, origin_y: f64, commands: &[PathCommand]) -> Option<RegionRect> {
    let mut bounds: Option<RegionRect> = None;
    let mut include = |x: f64, y: f64| {
        // Match RaTeX's own sentinel-coordinate policy for legacy KaTeX paths.
        if x.abs() <= 50.0
            && y.abs() <= 50.0
            && let Some(point) = RegionRect::new(
                (origin_x + x) as f32,
                (origin_y + y) as f32,
                (origin_x + x) as f32,
                (origin_y + y) as f32,
            )
        {
            bounds = Some(bounds.map_or(point, |current| current.union(point)));
        }
    };
    for command in commands {
        match command {
            PathCommand::MoveTo { x, y } | PathCommand::LineTo { x, y } => include(*x, *y),
            PathCommand::CubicTo {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => {
                include(*x1, *y1);
                include(*x2, *y2);
                include(*x, *y);
            }
            PathCommand::QuadTo { x1, y1, x, y } => {
                include(*x1, *y1);
                include(*x, *y);
            }
            PathCommand::Close => {}
        }
    }
    bounds
}

pub(crate) fn build_hit_regions(
    definitions: &[PedagogicalRegion],
    ownership: &[Option<NodeId>],
    item_rectangles: &[Option<RegionRect>],
) -> Result<(Vec<HitRegion>, Vec<NodeId>), RenderError> {
    #[derive(Default)]
    struct Accumulator {
        rectangles: Vec<RegionRect>,
        item_indices: Vec<u32>,
    }

    let definitions_by_id = definitions
        .iter()
        .map(|definition| (definition.node_id, definition))
        .collect::<HashMap<_, _>>();
    let mut accumulated: HashMap<NodeId, Accumulator> = HashMap::new();
    for (index, (owner, rectangle)) in ownership.iter().zip(item_rectangles).enumerate() {
        let (Some(owner), Some(rectangle)) = (owner, rectangle) else {
            continue;
        };
        let mut current = *owner;
        let item_index = u32::try_from(index)
            .map_err(|_| RenderError::InvalidRegion("too many display items".to_owned()))?;
        let mut visited = HashSet::new();
        loop {
            if !visited.insert(current) {
                return Err(RenderError::InvalidRegion(format!(
                    "cycle in region parent chain at {:?}",
                    current
                )));
            }
            let accumulator = accumulated.entry(current).or_default();
            accumulator.rectangles.push(*rectangle);
            accumulator.item_indices.push(item_index);
            let Some(parent) = definitions_by_id
                .get(&current)
                .and_then(|definition| definition.parent)
            else {
                break;
            };
            if !definitions_by_id.contains_key(&parent) {
                break;
            }
            current = parent;
        }
    }

    let mut regions = Vec::new();
    for definition in definitions {
        let Some(mut accumulator) = accumulated.remove(&definition.node_id) else {
            continue;
        };
        if accumulator.rectangles.is_empty() {
            continue;
        }
        accumulator.rectangles.sort_by(|left, right| {
            left.min_y
                .total_cmp(&right.min_y)
                .then_with(|| left.min_x.total_cmp(&right.min_x))
                .then_with(|| left.max_y.total_cmp(&right.max_y))
                .then_with(|| left.max_x.total_cmp(&right.max_x))
        });
        accumulator.rectangles.dedup();
        accumulator.item_indices.sort_unstable();
        accumulator.item_indices.dedup();
        let bounds = accumulator
            .rectangles
            .iter()
            .copied()
            .reduce(RegionRect::union)
            .ok_or_else(|| RenderError::InvalidRegion("empty region geometry".to_owned()))?;
        let display_item_ids = accumulator
            .item_indices
            .iter()
            .map(|index| DisplayItemId(u64::from(*index)))
            .collect::<Vec<_>>();
        regions.push(HitRegion {
            metadata: HitRegionMetadata {
                node_id: definition.node_id,
                depth: definition.depth,
                pedagogical_priority: definition.pedagogical_priority,
                original_span: definition.source_span,
                expanded_span: definition.expanded_span,
                tooltip: definition.tooltip.clone(),
                display_item_ids,
                decorative: false,
            },
            node_id: definition.node_id,
            rectangles: accumulator.rectangles,
            bounds,
            depth: definition.depth,
            pedagogical_priority: definition.pedagogical_priority,
            source_span: definition.source_span,
            expanded_span: definition.expanded_span,
            parent: definition
                .parent
                .filter(|parent| definitions_by_id.contains_key(parent)),
            display_item_indices: accumulator.item_indices,
            keyboard_order: None,
        });
    }

    let focusable = definitions
        .iter()
        .filter(|definition| definition.keyboard_focusable)
        .map(|definition| definition.node_id)
        .collect::<HashSet<_>>();
    let mut keyboard_indices = (0..regions.len())
        .filter(|index| focusable.contains(&regions[*index].node_id))
        .collect::<Vec<_>>();
    keyboard_indices.sort_by(|&left, &right| {
        regions[left]
            .source_span
            .start
            .cmp(&regions[right].source_span.start)
            .then_with(|| {
                regions[left]
                    .bounds
                    .min_y
                    .total_cmp(&regions[right].bounds.min_y)
            })
            .then_with(|| {
                regions[left]
                    .bounds
                    .min_x
                    .total_cmp(&regions[right].bounds.min_x)
            })
            .then_with(|| regions[left].depth.cmp(&regions[right].depth))
            .then_with(|| regions[left].node_id.cmp(&regions[right].node_id))
    });
    let mut keyboard_regions = Vec::with_capacity(keyboard_indices.len());
    for (order, index) in keyboard_indices.into_iter().enumerate() {
        let order = u32::try_from(order)
            .map_err(|_| RenderError::InvalidRegion("too many keyboard regions".to_owned()))?;
        regions[index].keyboard_order = Some(order);
        keyboard_regions.push(regions[index].node_id);
    }

    regions.sort_by_key(|region| region.node_id);
    Ok((regions, keyboard_regions))
}

#[cfg(test)]
mod tests {
    use super::*;
    use tutor_latex::{NodeId, SourceSpan};

    #[test]
    fn crossing_spans_are_rejected_before_instrumentation() {
        let make = |node, start, end| PedagogicalRegion {
            node_id: NodeId(node),
            source_span: SourceSpan::new(start, end),
            render_span: SourceSpan::new(start, end),
            expanded_span: None,
            parent: None,
            depth: 0,
            pedagogical_priority: 0,
            keyboard_focusable: true,
            tooltip: tutor_latex::TooltipMetadata::default(),
        };
        assert!(validate_regions("abcd", "abcd", &[make(1, 0, 3), make(2, 2, 4)]).is_err());
    }
}

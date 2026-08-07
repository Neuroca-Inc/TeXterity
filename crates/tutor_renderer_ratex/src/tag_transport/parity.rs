use ratex_types::display_item::{DisplayItem, DisplayList};

use crate::model::RenderError;

const EPSILON: f64 = 1.0e-9;

pub(super) fn ensure(canonical: &DisplayList, tagged: &DisplayList) -> Result<(), RenderError> {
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
    (left - right).abs() <= EPSILON
}

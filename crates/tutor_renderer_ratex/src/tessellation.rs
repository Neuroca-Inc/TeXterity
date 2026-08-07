use ab_glyph::{Font, FontRef, OutlineCurve};
use egui::{Color32, Mesh, Painter, Pos2, Rect, vec2};
use lyon_path::Path;
use lyon_path::math::{Point, point};
use lyon_tessellation::geometry_builder::{VertexBuffers, simple_builder};
use lyon_tessellation::{FillOptions, FillTessellator, StrokeOptions, StrokeTessellator};
use ratex_font::FontId;
use ratex_types::color::Color;
use ratex_types::path_command::PathCommand;

use crate::model::RenderError;

const GLYPH_TOLERANCE_EM: f32 = 0.0005;
const PATH_STROKE_POINTS: f32 = 1.5;

#[derive(Clone, Debug)]
pub(crate) struct NormalizedMesh {
    vertices: Vec<Point>,
    indices: Vec<u32>,
}

pub(crate) fn glyph_outline_mesh(
    font_id: FontId,
    char_code: u32,
    font: &FontRef<'_>,
) -> Result<NormalizedMesh, RenderError> {
    let glyph_char = ratex_font::katex_ttf_glyph_char(font_id, char_code);
    let glyph_id = font.glyph_id(glyph_char);
    if glyph_id.0 == 0 {
        return Err(RenderError::Font(format!(
            "font {font_id} has no outline glyph for U+{char_code:04X}"
        )));
    }
    let curves = ratex_font_loader::outline_cache::get_or_compute_outline(font_id, font, glyph_id)
        .ok_or_else(|| {
            RenderError::Font(format!(
                "font {font_id} has no vector outline for U+{char_code:04X}"
            ))
        })?;
    let units_per_em = font.units_per_em().unwrap_or(1000.0);
    if !units_per_em.is_finite() || units_per_em <= 0.0 {
        return Err(RenderError::Font(format!(
            "font {font_id} has invalid units-per-em"
        )));
    }
    let path = glyph_outline_path(&curves, units_per_em)?;
    let mut geometry: VertexBuffers<Point, u16> = VertexBuffers::new();
    FillTessellator::new()
        .tessellate_path(
            &path,
            &FillOptions::non_zero().with_tolerance(GLYPH_TOLERANCE_EM),
            &mut simple_builder(&mut geometry),
        )
        .map_err(|error| {
            RenderError::Tessellation(format!("glyph U+{char_code:04X} in {font_id}: {error:?}"))
        })?;
    Ok(NormalizedMesh {
        vertices: geometry.vertices,
        indices: geometry.indices.into_iter().map(u32::from).collect(),
    })
}

fn glyph_outline_path(curves: &[OutlineCurve], units_per_em: f32) -> Result<Path, RenderError> {
    let mut builder = Path::builder();
    let mut last_end: Option<ab_glyph::Point> = None;
    let mut active = false;
    let normalized =
        |value: ab_glyph::Point| point(value.x / units_per_em, -value.y / units_per_em);

    for curve in curves {
        let (start, end) = match curve {
            OutlineCurve::Line(start, end) => (*start, *end),
            OutlineCurve::Quad(start, _, end) => (*start, *end),
            OutlineCurve::Cubic(start, _, _, end) => (*start, *end),
        };
        let new_contour = last_end.is_none_or(|previous| {
            (previous.x - start.x).abs() > 0.01 || (previous.y - start.y).abs() > 0.01
        });
        if new_contour {
            if active {
                builder.end(true);
            }
            builder.begin(normalized(start));
            active = true;
        }
        match curve {
            OutlineCurve::Line(_, end) => {
                builder.line_to(normalized(*end));
            }
            OutlineCurve::Quad(_, control, end) => {
                builder.quadratic_bezier_to(normalized(*control), normalized(*end));
            }
            OutlineCurve::Cubic(_, first, second, end) => {
                builder.cubic_bezier_to(normalized(*first), normalized(*second), normalized(*end));
            }
        }
        last_end = Some(end);
    }
    if active {
        builder.end(true);
    }
    let path = builder.build();
    if path.iter().next().is_none() {
        Err(RenderError::Font("glyph has an empty outline".to_owned()))
    } else {
        Ok(path)
    }
}

pub(crate) fn transform_mesh(
    normalized: &NormalizedMesh,
    origin: Pos2,
    scale: f32,
    color: Color32,
) -> Mesh {
    let mut mesh = Mesh::default();
    mesh.reserve_vertices(normalized.vertices.len());
    mesh.indices.extend_from_slice(&normalized.indices);
    for vertex in &normalized.vertices {
        mesh.colored_vertex(origin + vec2(vertex.x, vertex.y) * scale, color);
    }
    mesh
}

#[allow(clippy::too_many_arguments)]
pub(crate) fn paint_line(
    painter: &Painter,
    origin: Pos2,
    em: f32,
    x: f32,
    y: f32,
    width: f32,
    thickness: f32,
    color: Color32,
    dashed: bool,
) {
    let left = origin.x + x * em;
    let center_y = origin.y + y * em;
    let width = width * em;
    let thickness = (thickness * em).max(0.5);
    let top = center_y - thickness / 2.0;
    if !dashed {
        painter.rect_filled(
            Rect::from_min_size(Pos2::new(left, top), vec2(width, thickness)),
            0.0,
            color,
        );
        return;
    }

    let dash = (4.0 * thickness).max(1.0);
    let gap = (2.0 * thickness).max(1.0);
    let mut offset = 0.0;
    while offset < width {
        let segment = dash.min(width - offset);
        painter.rect_filled(
            Rect::from_min_size(Pos2::new(left + offset, top), vec2(segment, thickness)),
            0.0,
            color,
        );
        offset += dash + gap;
    }
}

pub(crate) fn tessellate_display_path(
    commands: &[PathCommand],
    fill: bool,
    em: f32,
    origin: Pos2,
    color: Color32,
) -> Result<Vec<Mesh>, RenderError> {
    // A DisplayItem::Path is one paint operation. Preserve all contours in one
    // lyon Path so EvenOdd can represent counters and holes.
    let path = display_path(commands, fill)?;
    if path.iter().next().is_none() {
        return Ok(Vec::new());
    }
    let mut geometry: VertexBuffers<Point, u16> = VertexBuffers::new();
    if fill {
        FillTessellator::new()
            .tessellate_path(
                &path,
                &FillOptions::even_odd().with_tolerance(GLYPH_TOLERANCE_EM),
                &mut simple_builder(&mut geometry),
            )
            .map_err(|error| {
                RenderError::Tessellation(format!("filled display path: {error:?}"))
            })?;
    } else {
        let width_em = PATH_STROKE_POINTS / em;
        StrokeTessellator::new()
            .tessellate_path(
                &path,
                &StrokeOptions::default()
                    .with_line_width(width_em)
                    .with_tolerance(GLYPH_TOLERANCE_EM),
                &mut simple_builder(&mut geometry),
            )
            .map_err(|error| {
                RenderError::Tessellation(format!("stroked display path: {error:?}"))
            })?;
    }
    let normalized = NormalizedMesh {
        vertices: geometry.vertices,
        indices: geometry.indices.into_iter().map(u32::from).collect(),
    };
    Ok(vec![transform_mesh(&normalized, origin, em, color)])
}

fn display_path(commands: &[PathCommand], close_for_fill: bool) -> Result<Path, RenderError> {
    let mut builder = Path::builder();
    let mut active = false;
    for command in commands {
        match command {
            PathCommand::MoveTo { x, y } => {
                if active {
                    builder.end(close_for_fill);
                }
                builder.begin(point(*x as f32, *y as f32));
                active = true;
            }
            PathCommand::LineTo { x, y } => {
                ensure_active(active)?;
                builder.line_to(point(*x as f32, *y as f32));
            }
            PathCommand::CubicTo {
                x1,
                y1,
                x2,
                y2,
                x,
                y,
            } => {
                ensure_active(active)?;
                builder.cubic_bezier_to(
                    point(*x1 as f32, *y1 as f32),
                    point(*x2 as f32, *y2 as f32),
                    point(*x as f32, *y as f32),
                );
            }
            PathCommand::QuadTo { x1, y1, x, y } => {
                ensure_active(active)?;
                builder.quadratic_bezier_to(
                    point(*x1 as f32, *y1 as f32),
                    point(*x as f32, *y as f32),
                );
            }
            PathCommand::Close => {
                if active {
                    builder.end(true);
                    active = false;
                }
            }
        }
    }
    if active {
        builder.end(close_for_fill);
    }
    Ok(builder.build())
}

fn ensure_active(active: bool) -> Result<(), RenderError> {
    if active {
        Ok(())
    } else {
        Err(RenderError::Tessellation(
            "display path draws before its first move-to".to_owned(),
        ))
    }
}

pub(crate) fn egui_color(color: Color) -> Color32 {
    let channel = |value: f32| (value.clamp(0.0, 1.0) * 255.0).round() as u8;
    Color32::from_rgba_unmultiplied(
        channel(color.r),
        channel(color.g),
        channel(color.b),
        channel(color.a),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compound_even_odd_path_tessellates_as_one_mesh() {
        let commands = [
            PathCommand::MoveTo { x: 0.0, y: 0.0 },
            PathCommand::LineTo { x: 2.0, y: 0.0 },
            PathCommand::LineTo { x: 2.0, y: 2.0 },
            PathCommand::LineTo { x: 0.0, y: 2.0 },
            PathCommand::Close,
            PathCommand::MoveTo { x: 0.5, y: 0.5 },
            PathCommand::LineTo { x: 1.5, y: 0.5 },
            PathCommand::LineTo { x: 1.5, y: 1.5 },
            PathCommand::LineTo { x: 0.5, y: 1.5 },
            PathCommand::Close,
        ];
        let meshes =
            tessellate_display_path(&commands, true, 40.0, Pos2::ZERO, Color32::BLACK).unwrap();
        assert_eq!(meshes.len(), 1);
        assert!(meshes[0].is_valid());
        assert!(!meshes[0].indices.is_empty());
    }
}

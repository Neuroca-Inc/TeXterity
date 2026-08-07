use std::collections::HashMap;
use std::sync::Arc;

use ab_glyph::FontRef;
use egui::{Color32, Painter, Pos2, Rect, vec2};
use ratex_font::FontId;
use ratex_types::color::Color;
use ratex_types::display_item::DisplayItem;
use tutor_latex::{CapabilityRegistry, CapabilityReport, MathTree};

use crate::MathRenderer;
use crate::mapping;
use crate::model::{FormulaLayout, MathStyle, PaintReport, PedagogicalRegion, RenderError};
use crate::tessellation::{
    NormalizedMesh, egui_color, glyph_outline_mesh, paint_line, tessellate_display_path,
    transform_mesh,
};

const DEFAULT_FONT_SIZE_POINTS: f32 = 40.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
struct GlyphKey {
    font: FontId,
    char_code: u32,
}

/// Production RaTeX-to-egui renderer. Glyphs are filled vector meshes from
/// bundled KaTeX outlines; PNG is never used as the live paint surface.
#[derive(Debug)]
pub struct RatexEguiRenderer {
    capabilities: CapabilityRegistry,
    font_size_points: f32,
    glyph_meshes: HashMap<GlyphKey, Arc<NormalizedMesh>>,
}

impl Default for RatexEguiRenderer {
    fn default() -> Self {
        Self::new()
    }
}

impl RatexEguiRenderer {
    pub fn new() -> Self {
        Self {
            capabilities: CapabilityRegistry::builtin(),
            font_size_points: DEFAULT_FONT_SIZE_POINTS,
            glyph_meshes: HashMap::new(),
        }
    }

    pub fn with_capabilities(capabilities: CapabilityRegistry) -> Self {
        Self {
            capabilities,
            ..Self::new()
        }
    }

    pub fn capabilities(&self) -> &CapabilityRegistry {
        &self.capabilities
    }

    pub fn font_size_points(&self) -> f32 {
        self.font_size_points
    }

    pub fn set_font_size_points(&mut self, font_size_points: f32) -> Result<(), RenderError> {
        validate_paint_geometry(Pos2::ZERO, font_size_points)?;
        self.font_size_points = font_size_points;
        Ok(())
    }

    pub fn layout(
        &mut self,
        tree: &MathTree,
        style: MathStyle,
    ) -> Result<FormulaLayout, RenderError> {
        mapping::layout_tree(tree, style, &self.capabilities)
    }

    /// Explicit-source entrypoint for corpus tests, diagnostic artifacts, and
    /// adapters which already hold tutor-owned region records.
    pub fn layout_source(
        &mut self,
        source: &str,
        regions: &[PedagogicalRegion],
        style: MathStyle,
        capability_report: CapabilityReport,
    ) -> Result<FormulaLayout, RenderError> {
        mapping::layout_source(source, source, regions, style, capability_report)
    }

    pub fn paint(
        &mut self,
        painter: &Painter,
        origin: Pos2,
        layout: &FormulaLayout,
    ) -> Result<PaintReport, RenderError> {
        self.paint_at_size(painter, origin, layout, self.font_size_points)
    }

    pub fn paint_at_size(
        &mut self,
        painter: &Painter,
        origin: Pos2,
        layout: &FormulaLayout,
        font_size_points: f32,
    ) -> Result<PaintReport, RenderError> {
        self.paint_at_size_impl(painter, origin, layout, font_size_points, None)
    }

    /// Paint with a theme-provided replacement for RaTeX's exact default
    /// black. Authored non-default colors are preserved unchanged.
    pub fn paint_at_size_with_foreground(
        &mut self,
        painter: &Painter,
        origin: Pos2,
        layout: &FormulaLayout,
        font_size_points: f32,
        foreground: Color32,
    ) -> Result<PaintReport, RenderError> {
        self.paint_at_size_impl(painter, origin, layout, font_size_points, Some(foreground))
    }

    fn paint_at_size_impl(
        &mut self,
        painter: &Painter,
        origin: Pos2,
        layout: &FormulaLayout,
        font_size_points: f32,
        default_foreground: Option<Color32>,
    ) -> Result<PaintReport, RenderError> {
        validate_paint_geometry(origin, font_size_points)?;
        let fonts = ratex_font_loader::load_fonts_for_items("", &layout.backing.display_list.items)
            .map_err(RenderError::Font)?;

        let mut report = PaintReport::default();
        for item in &layout.backing.display_list.items {
            match item {
                DisplayItem::GlyphPath {
                    x,
                    y,
                    scale,
                    font,
                    char_code,
                    color,
                } => {
                    let font_id = FontId::parse(font).unwrap_or(FontId::MainRegular);
                    let bytes = fonts
                        .get(&font_id)
                        .or_else(|| fonts.get(&FontId::MainRegular));
                    let bytes = bytes.ok_or_else(|| {
                        RenderError::Font(format!("font {font_id} was not loaded"))
                    })?;
                    let font_ref =
                        FontRef::try_from_slice_and_index(bytes, 0).map_err(|error| {
                            RenderError::Font(format!("failed to parse font {font_id}: {error}"))
                        })?;
                    let normalized = self.glyph_mesh(font_id, *char_code, &font_ref)?;
                    let position = origin + vec2(*x as f32, *y as f32) * font_size_points;
                    let mesh = transform_mesh(
                        &normalized,
                        position,
                        *scale as f32 * font_size_points,
                        paint_color(*color, default_foreground),
                    );
                    if !mesh.is_empty() {
                        painter.add(mesh);
                        report.meshes_painted += 1;
                    }
                }
                DisplayItem::Line {
                    x,
                    y,
                    width,
                    thickness,
                    color,
                    dashed,
                } => paint_line(
                    painter,
                    origin,
                    font_size_points,
                    *x as f32,
                    *y as f32,
                    *width as f32,
                    *thickness as f32,
                    paint_color(*color, default_foreground),
                    *dashed,
                ),
                DisplayItem::Rect {
                    x,
                    y,
                    width,
                    height,
                    color,
                } => {
                    let min = origin + vec2(*x as f32, *y as f32) * font_size_points;
                    let size = vec2(*width as f32, *height as f32) * font_size_points;
                    painter.rect_filled(
                        Rect::from_min_size(min, size),
                        0.0,
                        paint_color(*color, default_foreground),
                    );
                }
                DisplayItem::Path {
                    x,
                    y,
                    commands,
                    fill,
                    color,
                } => {
                    let meshes = tessellate_display_path(
                        commands,
                        *fill,
                        font_size_points,
                        origin + vec2(*x as f32, *y as f32) * font_size_points,
                        paint_color(*color, default_foreground),
                    )?;
                    for mesh in meshes {
                        if !mesh.is_empty() {
                            painter.add(mesh);
                            report.meshes_painted += 1;
                        }
                    }
                }
            }
            report.display_items_painted += 1;
        }
        Ok(report)
    }

    pub fn glyph_cache_len(&self) -> usize {
        self.glyph_meshes.len()
    }

    fn glyph_mesh(
        &mut self,
        font_id: FontId,
        char_code: u32,
        font: &FontRef<'_>,
    ) -> Result<Arc<NormalizedMesh>, RenderError> {
        let key = GlyphKey {
            font: font_id,
            char_code,
        };
        if let Some(cached) = self.glyph_meshes.get(&key) {
            return Ok(Arc::clone(cached));
        }
        let mesh = Arc::new(glyph_outline_mesh(font_id, char_code, font)?);
        self.glyph_meshes.insert(key, Arc::clone(&mesh));
        Ok(mesh)
    }
}

fn paint_color(color: Color, default_foreground: Option<Color32>) -> Color32 {
    if color == Color::BLACK {
        default_foreground.unwrap_or_else(|| egui_color(color))
    } else {
        egui_color(color)
    }
}

impl MathRenderer for RatexEguiRenderer {
    fn capabilities(&self) -> &CapabilityRegistry {
        &self.capabilities
    }

    fn layout(&mut self, tree: &MathTree, style: MathStyle) -> Result<FormulaLayout, RenderError> {
        RatexEguiRenderer::layout(self, tree, style)
    }

    fn paint(
        &mut self,
        painter: &Painter,
        origin: Pos2,
        layout: &FormulaLayout,
    ) -> Result<PaintReport, RenderError> {
        RatexEguiRenderer::paint(self, painter, origin, layout)
    }
}

fn validate_paint_geometry(origin: Pos2, font_size_points: f32) -> Result<(), RenderError> {
    if origin.x.is_finite()
        && origin.y.is_finite()
        && font_size_points.is_finite()
        && font_size_points > 0.0
    {
        Ok(())
    } else {
        Err(RenderError::NonFiniteGeometry(
            "paint origin and font size must be finite; font size must be positive".to_owned(),
        ))
    }
}

#[cfg(test)]
mod tests {
    use egui::{Context, RawInput, Shape};
    use ratex_types::display_item::DisplayList;
    use ratex_types::path_command::PathCommand;

    use super::*;
    use crate::model::{FormulaBacking, FormulaMetrics, RenderVersionManifest};

    const AUTHORED_RED: Color = Color::rgb(1.0, 0.0, 0.0);

    #[test]
    fn themed_foreground_recolors_exact_black_for_every_display_item_kind() {
        let layout = all_display_item_kinds();
        let foreground = Color32::from_rgb(73, 211, 195);
        let (report, colors) = painted_colors(&layout, Some(foreground));

        assert_eq!(report.display_items_painted, 8);
        assert_eq!(report.meshes_painted, 4);
        assert_eq!(
            colors,
            vec![
                foreground,
                Color32::RED,
                foreground,
                Color32::RED,
                foreground,
                Color32::RED,
                foreground,
                Color32::RED,
            ]
        );
    }

    #[test]
    fn legacy_paint_path_preserves_ratex_colors() {
        let layout = all_display_item_kinds();
        let (report, colors) = painted_colors(&layout, None);

        assert_eq!(report.display_items_painted, 8);
        assert_eq!(report.meshes_painted, 4);
        assert_eq!(
            colors,
            vec![
                Color32::BLACK,
                Color32::RED,
                Color32::BLACK,
                Color32::RED,
                Color32::BLACK,
                Color32::RED,
                Color32::BLACK,
                Color32::RED,
            ]
        );
    }

    #[test]
    fn foreground_substitution_requires_exact_ratex_black() {
        let foreground = Color32::from_rgb(73, 211, 195);
        let near_black = Color::rgb(1.0 / 255.0, 0.0, 0.0);

        assert_eq!(paint_color(Color::BLACK, Some(foreground)), foreground);
        assert_eq!(
            paint_color(near_black, Some(foreground)),
            Color32::from_rgb(1, 0, 0)
        );
    }

    fn painted_colors(
        layout: &FormulaLayout,
        foreground: Option<Color32>,
    ) -> (PaintReport, Vec<Color32>) {
        let context = Context::default();
        let mut renderer = RatexEguiRenderer::new();
        let mut report = None;
        let output = context.run_ui(RawInput::default(), |ui| {
            report = Some(match foreground {
                Some(foreground) => renderer.paint_at_size_with_foreground(
                    ui.painter(),
                    Pos2::new(10.0, 10.0),
                    layout,
                    10.0,
                    foreground,
                ),
                None => renderer.paint_at_size(ui.painter(), Pos2::new(10.0, 10.0), layout, 10.0),
            });
        });
        let report = report.expect("paint was called").expect("paint succeeds");
        let mut colors = Vec::new();
        for clipped in &output.shapes {
            collect_paint_colors(&clipped.shape, &mut colors);
        }
        output.drop_without_applying_deltas();
        (report, colors)
    }

    fn collect_paint_colors(shape: &Shape, colors: &mut Vec<Color32>) {
        match shape {
            Shape::Vec(shapes) => {
                for shape in shapes {
                    collect_paint_colors(shape, colors);
                }
            }
            Shape::Mesh(mesh) if !mesh.vertices.is_empty() => {
                let color = mesh.vertices[0].color;
                assert!(mesh.vertices.iter().all(|vertex| vertex.color == color));
                colors.push(color);
            }
            Shape::Rect(rect) => colors.push(rect.fill),
            _ => {}
        }
    }

    fn all_display_item_kinds() -> FormulaLayout {
        let mut items = Vec::new();
        for (index, color) in [Color::BLACK, AUTHORED_RED].into_iter().enumerate() {
            items.push(DisplayItem::GlyphPath {
                x: index as f64,
                y: 1.0,
                scale: 1.0,
                font: "Main-Regular".to_owned(),
                char_code: u32::from('A'),
                color,
            });
        }
        for (index, color) in [Color::BLACK, AUTHORED_RED].into_iter().enumerate() {
            items.push(DisplayItem::Line {
                x: (index + 2) as f64,
                y: 1.0,
                width: 0.75,
                thickness: 0.1,
                color,
                dashed: false,
            });
        }
        for (index, color) in [Color::BLACK, AUTHORED_RED].into_iter().enumerate() {
            items.push(DisplayItem::Rect {
                x: (index + 4) as f64,
                y: 0.0,
                width: 0.75,
                height: 0.75,
                color,
            });
        }
        for (index, color) in [Color::BLACK, AUTHORED_RED].into_iter().enumerate() {
            items.push(DisplayItem::Path {
                x: (index + 6) as f64,
                y: 0.0,
                commands: vec![
                    PathCommand::MoveTo { x: 0.0, y: 0.0 },
                    PathCommand::LineTo { x: 0.75, y: 0.0 },
                    PathCommand::LineTo { x: 0.0, y: 0.75 },
                    PathCommand::Close,
                ],
                fill: true,
                color,
            });
        }

        FormulaLayout {
            source: String::new(),
            expanded_source: String::new(),
            metrics: FormulaMetrics {
                width_em: 8.0,
                height_em: 1.0,
                depth_em: 0.0,
                baseline_em: 1.0,
            },
            hit_regions: Vec::new(),
            item_mappings: Vec::new(),
            keyboard_regions: Vec::new(),
            capability_report: CapabilityReport::default(),
            version_manifest: RenderVersionManifest::default(),
            backing: FormulaBacking {
                display_list: DisplayList {
                    items,
                    width: 8.0,
                    height: 1.0,
                    depth: 0.0,
                },
            },
        }
    }
}

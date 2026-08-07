use std::cmp::Ordering;
use std::collections::BTreeMap;

use ratex_types::display_item::DisplayList;
use serde::{Deserialize, Serialize};
use thiserror::Error;
use tutor_latex::{
    CapabilityReport, DisplayItemId, HitRegionMetadata, NodeId, SourceSpan, TooltipMetadata,
};

/// Tutor-facing math style.  This mirrors only the stable subset the product
/// admits; the RaTeX style enum is intentionally not public here.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MathStyle {
    #[default]
    Display,
    Text,
    Script,
    ScriptScript,
}

/// Axis-aligned geometry in RaTeX em units, with y increasing downward.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct RegionRect {
    pub min_x: f32,
    pub min_y: f32,
    pub max_x: f32,
    pub max_y: f32,
}

impl RegionRect {
    pub fn new(min_x: f32, min_y: f32, max_x: f32, max_y: f32) -> Option<Self> {
        if ![min_x, min_y, max_x, max_y].into_iter().all(f32::is_finite) {
            return None;
        }
        let rect = Self {
            min_x: min_x.min(max_x),
            min_y: min_y.min(max_y),
            max_x: min_x.max(max_x),
            max_y: min_y.max(max_y),
        };
        Some(rect)
    }

    pub const fn is_finite(self) -> bool {
        self.min_x.is_finite()
            && self.min_y.is_finite()
            && self.max_x.is_finite()
            && self.max_y.is_finite()
    }

    pub fn width(self) -> f32 {
        (self.max_x - self.min_x).max(0.0)
    }

    pub fn height(self) -> f32 {
        (self.max_y - self.min_y).max(0.0)
    }

    pub fn area(self) -> f32 {
        self.width() * self.height()
    }

    pub fn contains(self, point: egui::Pos2) -> bool {
        point.x >= self.min_x
            && point.x <= self.max_x
            && point.y >= self.min_y
            && point.y <= self.max_y
    }

    pub fn union(self, other: Self) -> Self {
        Self {
            min_x: self.min_x.min(other.min_x),
            min_y: self.min_y.min(other.min_y),
            max_x: self.max_x.max(other.max_x),
            max_y: self.max_y.max(other.max_y),
        }
    }

    pub fn to_points(self, origin: egui::Pos2, font_size_points: f32) -> egui::Rect {
        egui::Rect::from_min_max(
            origin + egui::vec2(self.min_x, self.min_y) * font_size_points,
            origin + egui::vec2(self.max_x, self.max_y) * font_size_points,
        )
    }
}

/// Input identity used by the tagged-layout transport.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PedagogicalRegion {
    pub node_id: NodeId,
    /// Exact canonical/original fragment used by hover teaching.
    pub source_span: SourceSpan,
    /// Parse-safe span in the expanded source which owns the visible ink.
    pub render_span: SourceSpan,
    pub expanded_span: Option<SourceSpan>,
    pub parent: Option<NodeId>,
    pub depth: u16,
    pub pedagogical_priority: i16,
    pub keyboard_focusable: bool,
    pub tooltip: TooltipMetadata,
}

/// Ownership record for one private RaTeX display item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisplayItemMapping {
    pub display_item_id: DisplayItemId,
    pub display_item_index: u32,
    pub node_id: Option<NodeId>,
    pub decorative: bool,
}

/// A semantic hover/focus target.  Rectangles are item-level ink bounds; the
/// union is cached for efficient smallest/deepest hit selection.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct HitRegion {
    pub metadata: HitRegionMetadata,
    pub node_id: NodeId,
    pub rectangles: Vec<RegionRect>,
    pub bounds: RegionRect,
    pub depth: u16,
    pub pedagogical_priority: i16,
    pub source_span: SourceSpan,
    pub expanded_span: Option<SourceSpan>,
    pub parent: Option<NodeId>,
    pub display_item_indices: Vec<u32>,
    pub keyboard_order: Option<u32>,
}

impl HitRegion {
    pub fn contains_em(&self, point: egui::Pos2) -> bool {
        self.rectangles.iter().any(|rect| rect.contains(point))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct FormulaMetrics {
    pub width_em: f32,
    pub height_em: f32,
    pub depth_em: f32,
    pub baseline_em: f32,
}

impl FormulaMetrics {
    pub fn total_height_em(self) -> f32 {
        self.height_em + self.depth_em
    }

    pub fn bounds(self) -> RegionRect {
        RegionRect {
            min_x: 0.0,
            min_y: 0.0,
            max_x: self.width_em,
            max_y: self.total_height_em(),
        }
    }
}

#[derive(Clone, Debug)]
pub(crate) struct FormulaBacking {
    pub(crate) display_list: DisplayList,
}

/// Complete tutor-facing result.  Its drawable backing is opaque.
#[derive(Clone, Debug)]
pub struct FormulaLayout {
    pub source: String,
    pub expanded_source: String,
    pub metrics: FormulaMetrics,
    pub hit_regions: Vec<HitRegion>,
    pub item_mappings: Vec<DisplayItemMapping>,
    pub keyboard_regions: Vec<NodeId>,
    pub capability_report: CapabilityReport,
    pub version_manifest: RenderVersionManifest,
    pub(crate) backing: FormulaBacking,
}

impl FormulaLayout {
    pub fn display_item_count(&self) -> usize {
        self.backing.display_list.items.len()
    }

    pub fn region(&self, node_id: NodeId) -> Option<&HitRegion> {
        self.hit_regions
            .iter()
            .find(|region| region.node_id == node_id)
    }

    /// Choose the smallest ink target, breaking ties toward deeper and more
    /// pedagogically preferred nodes.  Holding Shift advances exactly one
    /// configured parent from that default target.
    pub fn hit_test_em(&self, point: egui::Pos2, shift: bool) -> Option<&HitRegion> {
        let selected = self
            .hit_regions
            .iter()
            .filter(|region| region.contains_em(point))
            .min_by(|left, right| compare_hit_regions(left, right))?;

        if shift {
            selected
                .parent
                .and_then(|parent| self.region(parent))
                .or(Some(selected))
        } else {
            Some(selected)
        }
    }

    pub fn hit_test_points(
        &self,
        point: egui::Pos2,
        origin: egui::Pos2,
        font_size_points: f32,
        shift: bool,
    ) -> Option<&HitRegion> {
        if !font_size_points.is_finite() || font_size_points <= 0.0 {
            return None;
        }
        let local = (point - origin) / font_size_points;
        self.hit_test_em(egui::pos2(local.x, local.y), shift)
    }

    pub fn to_svg(&self, options: SvgExportOptions) -> Result<String, RenderError> {
        options.validate()?;
        let upstream = ratex_svg::SvgOptions {
            font_size: f64::from(options.font_size),
            padding: f64::from(options.padding),
            stroke_width: f64::from(options.stroke_width),
            embed_glyphs: true,
            font_dir: String::new(),
        };
        Ok(ratex_svg::render_to_svg(
            &self.backing.display_list,
            &upstream,
        ))
    }

    pub fn to_png(&self, options: RasterExportOptions) -> Result<Vec<u8>, RenderError> {
        options.validate()?;
        let upstream = ratex_render::RenderOptions {
            font_size: options.font_size,
            padding: options.padding,
            background_color: ratex_types::color::Color::new(
                options.background_rgba[0],
                options.background_rgba[1],
                options.background_rgba[2],
                options.background_rgba[3],
            ),
            font_dir: String::new(),
            device_pixel_ratio: options.device_pixel_ratio,
        };
        ratex_render::render_to_png(&self.backing.display_list, &upstream)
            .map_err(RenderError::Export)
    }
}

fn compare_hit_regions(left: &HitRegion, right: &HitRegion) -> Ordering {
    left.bounds
        .area()
        .partial_cmp(&right.bounds.area())
        .unwrap_or(Ordering::Equal)
        .then_with(|| right.pedagogical_priority.cmp(&left.pedagogical_priority))
        .then_with(|| right.depth.cmp(&left.depth))
        .then_with(|| left.source_span.start.cmp(&right.source_span.start))
        .then_with(|| left.node_id.cmp(&right.node_id))
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SvgExportOptions {
    pub font_size: f32,
    pub padding: f32,
    pub stroke_width: f32,
}

impl Default for SvgExportOptions {
    fn default() -> Self {
        Self {
            font_size: 40.0,
            padding: 10.0,
            stroke_width: 1.5,
        }
    }
}

impl SvgExportOptions {
    fn validate(self) -> Result<(), RenderError> {
        validate_positive("SVG font size", self.font_size)?;
        validate_nonnegative("SVG padding", self.padding)?;
        validate_positive("SVG stroke width", self.stroke_width)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RasterExportOptions {
    pub font_size: f32,
    pub padding: f32,
    pub device_pixel_ratio: f32,
    pub background_rgba: [f32; 4],
}

impl Default for RasterExportOptions {
    fn default() -> Self {
        Self {
            font_size: 40.0,
            padding: 10.0,
            device_pixel_ratio: 1.0,
            background_rgba: [0.0, 0.0, 0.0, 0.0],
        }
    }
}

impl RasterExportOptions {
    fn validate(self) -> Result<(), RenderError> {
        validate_positive("PNG font size", self.font_size)?;
        validate_nonnegative("PNG padding", self.padding)?;
        validate_positive("PNG device pixel ratio", self.device_pixel_ratio)?;
        if self
            .background_rgba
            .iter()
            .all(|component| component.is_finite() && (0.0..=1.0).contains(component))
        {
            Ok(())
        } else {
            Err(RenderError::NonFiniteGeometry(
                "invalid PNG background color".to_owned(),
            ))
        }
    }
}

fn validate_positive(name: &str, value: f32) -> Result<(), RenderError> {
    if value.is_finite() && value > 0.0 {
        Ok(())
    } else {
        Err(RenderError::NonFiniteGeometry(format!(
            "{name} must be finite and positive"
        )))
    }
}

fn validate_nonnegative(name: &str, value: f32) -> Result<(), RenderError> {
    if value.is_finite() && value >= 0.0 {
        Ok(())
    } else {
        Err(RenderError::NonFiniteGeometry(format!(
            "{name} must be finite and nonnegative"
        )))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PaintReport {
    pub display_items_painted: usize,
    pub meshes_painted: usize,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct RenderVersionManifest {
    pub adapter: String,
    pub upstream: BTreeMap<String, String>,
}

impl Default for RenderVersionManifest {
    fn default() -> Self {
        let upstream = [
            ("ratex-font", "0.1.14"),
            ("ratex-font-loader", "0.1.14"),
            ("ratex-katex-fonts", "0.1.14"),
            ("ratex-layout", "0.1.14"),
            ("ratex-lexer", "0.1.14"),
            ("ratex-parser", "0.1.14"),
            ("ratex-render", "0.1.14"),
            ("ratex-svg", "0.1.14"),
            ("ratex-types", "0.1.14"),
            ("ratex-unicode-font", "0.1.14"),
        ]
        .into_iter()
        .map(|(name, version)| (name.to_owned(), version.to_owned()))
        .collect();
        Self {
            adapter: env!("CARGO_PKG_VERSION").to_owned(),
            upstream,
        }
    }
}

#[derive(Debug, Error)]
pub enum RenderError {
    #[error("RaTeX parse failed: {0}")]
    Parse(String),
    #[error("invalid source-to-region mapping: {0}")]
    InvalidRegion(String),
    #[error("tagged layout changed canonical geometry: {0}")]
    GeometryParity(String),
    #[error("renderer produced non-finite geometry: {0}")]
    NonFiniteGeometry(String),
    #[error("font loading failed: {0}")]
    Font(String),
    #[error("vector tessellation failed: {0}")]
    Tessellation(String),
    #[error("renderer export failed: {0}")]
    Export(String),
}

/// Backward-compatible spelling used by early integration code.
pub type RendererError = RenderError;

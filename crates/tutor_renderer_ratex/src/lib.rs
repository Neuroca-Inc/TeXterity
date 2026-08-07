#![forbid(unsafe_code)]
//! Native RaTeX integration boundary for TeXterity.
//!
//! RaTeX's parser, layout boxes, display list, and font machinery deliberately
//! remain private to this crate.  Public callers work only with tutor-owned
//! syntax identities and renderer-neutral geometry.

mod geometry;
mod mapping;
mod mhchem_transport;
mod model;
mod paint;
mod tag_transport;
mod tessellation;

pub use model::{
    DisplayItemMapping, FormulaLayout, FormulaMetrics, HitRegion, MathStyle, PaintReport,
    PedagogicalRegion, RasterExportOptions, RegionRect, RenderError, RenderVersionManifest,
    RendererError, SvgExportOptions,
};
pub use paint::RatexEguiRenderer;
pub use tutor_latex::{CapabilityRegistry, CapabilityReport};

use egui::{Painter, Pos2};
use tutor_latex::MathTree;

/// Tutor-owned rendering contract.  No upstream RaTeX type crosses it.
pub trait MathRenderer {
    fn capabilities(&self) -> &CapabilityRegistry;

    fn layout(&mut self, tree: &MathTree, style: MathStyle) -> Result<FormulaLayout, RenderError>;

    fn paint(
        &mut self,
        painter: &Painter,
        origin: Pos2,
        layout: &FormulaLayout,
    ) -> Result<PaintReport, RenderError>;
}

/// Deterministic SVG/export facade over the same verified display list used by
/// the native painter.
#[derive(Clone, Copy, Debug, Default)]
pub struct RatexSvgTestRenderer;

impl RatexSvgTestRenderer {
    pub fn render(
        &self,
        layout: &FormulaLayout,
        options: SvgExportOptions,
    ) -> Result<String, RenderError> {
        layout.to_svg(options)
    }
}

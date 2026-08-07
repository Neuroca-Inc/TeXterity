//! Complete tutor-LaTeX-to-RaTeX validation pipeline.

use std::cell::RefCell;
use std::fmt::Write as _;

use tutor_content::FormulaValidator;
use tutor_latex::{MacroProfiles, MathNode, MathNodeKind, MathTree, parse, parse_with_profile};
use tutor_renderer_ratex::{
    FormulaLayout, MathStyle, RasterExportOptions, RatexEguiRenderer, RatexSvgTestRenderer,
    SvgExportOptions,
};

/// Deterministic artifact and mapping counts from one native render.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct NativeArtifact {
    pub svg: String,
    pub display_items: usize,
    pub painted_items: usize,
    pub hit_regions: usize,
}

/// Interior-mutably cached renderer suitable for the content validator trait.
#[derive(Debug)]
pub struct NativeFormulaValidator {
    renderer: RefCell<RatexEguiRenderer>,
    paint_context: egui::Context,
    profiles: MacroProfiles,
}

impl Default for NativeFormulaValidator {
    fn default() -> Self {
        Self {
            renderer: RefCell::new(RatexEguiRenderer::new()),
            paint_context: egui::Context::default(),
            profiles: MacroProfiles::builtin(),
        }
    }
}

impl NativeFormulaValidator {
    /// Runs parsing, layout, mapping checks, and self-contained SVG export.
    pub fn render(
        &self,
        source: &str,
        profile_id: Option<&str>,
        style: MathStyle,
    ) -> Result<NativeArtifact, String> {
        let layout = self.validated_layout(source, profile_id, style)?;
        let svg = RatexSvgTestRenderer
            .render(&layout, SvgExportOptions::default())
            .map_err(|error| format!("native SVG export failed: {error}"))?;
        validate_svg(&svg)?;
        let painted_items = validate_egui_paint(
            &self.paint_context,
            &mut self.renderer.borrow_mut(),
            &layout,
        )?;
        Ok(NativeArtifact {
            svg,
            display_items: layout.display_item_count(),
            painted_items,
            hit_regions: layout.hit_regions.len(),
        })
    }

    /// Produces a deterministic raster artifact from the same validated layout.
    pub fn render_png(
        &self,
        source: &str,
        profile_id: Option<&str>,
        style: MathStyle,
    ) -> Result<Vec<u8>, String> {
        let layout = self.validated_layout(source, profile_id, style)?;
        let png = layout
            .to_png(RasterExportOptions::default())
            .map_err(|error| format!("native PNG export failed: {error}"))?;
        if !png.starts_with(b"\x89PNG\r\n\x1a\n") {
            return Err("native PNG export returned an invalid signature".to_owned());
        }
        Ok(png)
    }

    /// Renders the formula with deterministic source-linked hit rectangles.
    pub fn render_overlay_svg(
        &self,
        source: &str,
        profile_id: Option<&str>,
        style: MathStyle,
    ) -> Result<String, String> {
        let layout = self.validated_layout(source, profile_id, style)?;
        let options = SvgExportOptions::default();
        let svg = RatexSvgTestRenderer
            .render(&layout, options)
            .map_err(|error| format!("native SVG export failed: {error}"))?;
        let overlay = overlay_svg(&svg, &layout, options)?;
        validate_svg(&overlay)?;
        Ok(overlay)
    }

    fn validated_layout(
        &self,
        source: &str,
        profile_id: Option<&str>,
        style: MathStyle,
    ) -> Result<FormulaLayout, String> {
        let tree = match profile_id {
            Some(profile_id) => {
                let profile = self
                    .profiles
                    .get(profile_id)
                    .ok_or_else(|| format!("unknown bounded macro profile `{profile_id}`"))?;
                parse_with_profile(source, profile)
            }
            None => parse(source),
        }
        .map_err(|diagnostics| format!("tutor LaTeX parse failed: {diagnostics:?}"))?;
        tree.validate_links()
            .map_err(|error| format!("tutor tree invariant failed: {error}"))?;
        let layout = self
            .renderer
            .borrow_mut()
            .layout(&tree, style)
            .map_err(|error| format!("native RaTeX layout failed: {error}"))?;
        validate_layout(&tree, &layout)?;
        Ok(layout)
    }

    fn render_with_any_builtin_profile(&self, source: &str) -> Result<NativeArtifact, String> {
        let mut errors = Vec::new();
        match self.render(source, None, MathStyle::Display) {
            Ok(artifact) => return Ok(artifact),
            Err(error) => errors.push(format!("without macros: {error}")),
        }
        for (profile_id, _) in self.profiles.iter() {
            match self.render(source, Some(profile_id), MathStyle::Display) {
                Ok(artifact) => return Ok(artifact),
                Err(error) => errors.push(format!("with {profile_id}: {error}")),
            }
        }
        Err(format!(
            "formula failed every admitted native profile:\n{}",
            errors.join("\n")
        ))
    }
}

fn validate_egui_paint(
    context: &egui::Context,
    renderer: &mut RatexEguiRenderer,
    layout: &FormulaLayout,
) -> Result<usize, String> {
    let mut paint_result = None;
    let output = context.run_ui(egui::RawInput::default(), |ui| {
        paint_result = Some(renderer.paint(ui.painter(), egui::pos2(10.0, 10.0), layout));
    });
    let has_shapes = !output.shapes.is_empty();
    output.drop_without_applying_deltas();
    let report = paint_result
        .ok_or_else(|| "native egui painter did not return a report".to_owned())?
        .map_err(|error| format!("native egui paint failed: {error}"))?;
    if report.display_items_painted != layout.display_item_count() {
        return Err(format!(
            "native egui painter consumed {} of {} display items",
            report.display_items_painted,
            layout.display_item_count()
        ));
    }
    if layout.display_item_count() > 0 && !has_shapes {
        return Err("native egui painter produced no vector shapes".to_owned());
    }
    Ok(report.display_items_painted)
}

impl FormulaValidator for NativeFormulaValidator {
    fn validate_formula(&self, source: &str) -> Result<(), String> {
        self.render_with_any_builtin_profile(source).map(|_| ())
    }
}

fn validate_layout(tree: &MathTree, layout: &FormulaLayout) -> Result<(), String> {
    let metrics = layout.metrics;
    if ![
        metrics.width_em,
        metrics.height_em,
        metrics.depth_em,
        metrics.baseline_em,
    ]
    .into_iter()
    .all(f32::is_finite)
        || metrics.width_em < 0.0
        || metrics.height_em < 0.0
        || metrics.depth_em < 0.0
    {
        return Err("renderer produced non-finite or negative formula geometry".to_owned());
    }
    if !layout.capability_report.is_live_supported() {
        return Err(format!(
            "formula uses a non-live renderer capability: {:?}",
            layout.capability_report.gaps
        ));
    }
    if layout.display_item_count() != layout.item_mappings.len() {
        return Err(format!(
            "display-list mapping is incomplete: {} items, {} mappings",
            layout.display_item_count(),
            layout.item_mappings.len()
        ));
    }
    for (expected_index, mapping) in layout.item_mappings.iter().enumerate() {
        if usize::try_from(mapping.display_item_index).ok() != Some(expected_index) {
            return Err(format!(
                "display-list mapping index drifted: expected {expected_index}, found {}",
                mapping.display_item_index
            ));
        }
        match (mapping.node_id, mapping.decorative) {
            (Some(node_id), false)
                if tree.node(node_id).is_some() && layout.region(node_id).is_some() => {}
            (None, true) => {}
            (Some(node_id), false) => {
                return Err(format!(
                    "display item {} maps to node {node_id:?} without a hit region",
                    mapping.display_item_index
                ));
            }
            _ => {
                return Err(format!(
                    "display item {} is neither node-owned nor explicitly decorative",
                    mapping.display_item_index
                ));
            }
        }
    }
    if layout.display_item_count() > 0 && layout.hit_regions.is_empty() {
        return Err("visible formula has no tutor hit regions".to_owned());
    }
    for region in &layout.hit_regions {
        if tree.node(region.node_id).is_none() {
            return Err(format!(
                "hit region references missing tutor node {:?}",
                region.node_id
            ));
        }
        if !region.bounds.is_finite()
            || region.rectangles.is_empty()
            || region
                .rectangles
                .iter()
                .any(|rectangle| !rectangle.is_finite())
        {
            return Err(format!(
                "node {:?} has invalid hit geometry",
                region.node_id
            ));
        }
        if region.display_item_indices.is_empty() {
            return Err(format!(
                "node {:?} has a hit region without display-item ownership",
                region.node_id
            ));
        }
        if region.display_item_indices.iter().any(|index| {
            usize::try_from(*index).map_or(true, |index| index >= layout.display_item_count())
        }) {
            return Err(format!(
                "node {:?} owns an out-of-range display item",
                region.node_id
            ));
        }
        let fragment = region
            .source_span
            .checked_slice(&tree.original_source)
            .map_err(|error| {
                format!("node {:?} has invalid source span: {error}", region.node_id)
            })?;
        if fragment != region.metadata.tooltip.original_fragment {
            return Err(format!(
                "node {:?} tooltip fragment does not match its exact source span",
                region.node_id
            ));
        }
        if region.metadata.original_span != region.source_span {
            return Err(format!(
                "node {:?} metadata/source span identity drifted",
                region.node_id
            ));
        }
    }
    for node in tree
        .nodes
        .iter()
        .filter(|node| requires_direct_teaching_region(tree, node))
    {
        if layout.region(node.id).is_none() {
            let fragment = node.original_fragment(tree).unwrap_or_default();
            return Err(format!(
                "pedagogically visible node {:?} ({:?}, `{fragment}`) has no source-linked hit region",
                node.id,
                node.kind.tag()
            ));
        }
    }
    for node_id in &layout.keyboard_regions {
        if layout.region(*node_id).is_none() {
            return Err(format!(
                "keyboard region {node_id:?} has no matching hit region"
            ));
        }
    }
    Ok(())
}

fn requires_direct_teaching_region(tree: &MathTree, node: &MathNode) -> bool {
    if node.original_span.is_empty()
        || node
            .original_fragment(tree)
            .is_none_or(|fragment| fragment.trim().is_empty())
        || tree.ancestors(node.id).any(|ancestor| {
            tree.node(ancestor).is_some_and(|ancestor| {
                ancestor
                    .command_registry_link
                    .as_deref()
                    .is_some_and(|name| matches!(name, "\\phantom" | "\\vphantom" | "\\hphantom"))
            })
        })
    {
        return false;
    }
    match &node.kind {
        MathNodeKind::Symbol(_) | MathNodeKind::Operator { .. } => true,
        MathNodeKind::Text(text) => !text.trim().is_empty(),
        MathNodeKind::Command(command) if node.children.is_empty() => !matches!(
            command.name.as_str(),
            "\\,"
                | "\\;"
                | "\\!"
                | "\\quad"
                | "\\qquad"
                | "\\middle"
                | "\\notag"
                | "\\nonumber"
                | "\\dashedLine"
        ),
        _ => false,
    }
}

fn validate_svg(svg: &str) -> Result<(), String> {
    let lowercase = svg.to_ascii_lowercase();
    if !lowercase.contains("<svg") {
        return Err("SVG renderer did not produce an <svg> root".to_owned());
    }
    for forbidden in [
        "<script",
        "javascript:",
        "href=\"http",
        "href='http",
        "url(http",
    ] {
        if lowercase.contains(forbidden) {
            return Err(format!(
                "SVG contains forbidden external or executable content `{forbidden}`"
            ));
        }
    }
    Ok(())
}

fn overlay_svg(
    formula_svg: &str,
    layout: &FormulaLayout,
    options: SvgExportOptions,
) -> Result<String, String> {
    const COLORS: [&str; 8] = [
        "#d1495b", "#00798c", "#edae49", "#30638e", "#6a4c93", "#2a9d8f", "#e76f51", "#5a189a",
    ];
    let closing = formula_svg
        .rfind("</svg>")
        .ok_or_else(|| "formula SVG has no closing root".to_owned())?;
    let mut output = String::with_capacity(formula_svg.len() + layout.hit_regions.len() * 256);
    output.push_str(&formula_svg[..closing]);
    write!(
        output,
        "<g id=\"hit-regions\" data-region-count=\"{}\" pointer-events=\"none\">",
        layout.hit_regions.len()
    )
    .map_err(|error| error.to_string())?;
    for region in &layout.hit_regions {
        let color = COLORS[region.node_id.index() % COLORS.len()];
        let fragment = xml_escape(&region.metadata.tooltip.original_fragment);
        let display_name = xml_escape(&region.metadata.tooltip.display_name);
        for (rectangle_index, rectangle) in region.rectangles.iter().enumerate() {
            let x = options.padding + rectangle.min_x * options.font_size;
            let y = options.padding + rectangle.min_y * options.font_size;
            let width = rectangle.width() * options.font_size;
            let height = rectangle.height() * options.font_size;
            write!(
                output,
                "<rect x=\"{x:.6}\" y=\"{y:.6}\" width=\"{width:.6}\" height=\"{height:.6}\" fill=\"{color}\" fill-opacity=\"0.12\" stroke=\"{color}\" stroke-width=\"1\" vector-effect=\"non-scaling-stroke\" data-node-id=\"{}\" data-rectangle-index=\"{rectangle_index}\" data-source-start=\"{}\" data-source-end=\"{}\" data-display-name=\"{display_name}\" data-source-fragment=\"{fragment}\"><title>node {} [{}..{}] {fragment}</title></rect>",
                region.node_id.0,
                region.source_span.start,
                region.source_span.end,
                region.node_id.0,
                region.source_span.start,
                region.source_span.end,
            )
            .map_err(|error| error.to_string())?;
        }
    }
    output.push_str("</g></svg>");
    Ok(output)
}

fn xml_escape(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for character in value.chars() {
        match character {
            '&' => escaped.push_str("&amp;"),
            '<' => escaped.push_str("&lt;"),
            '>' => escaped.push_str("&gt;"),
            '"' => escaped.push_str("&quot;"),
            '\'' => escaped.push_str("&apos;"),
            _ => escaped.push(character),
        }
    }
    escaped
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn vertical_slice_passes_complete_native_pipeline() {
        let artifact = NativeFormulaValidator::default()
            .render("x^{2}", Some("math.default"), MathStyle::Display)
            .expect("vertical slice should render with exact mapping");
        assert!(artifact.display_items > 0);
        assert!(artifact.hit_regions >= 2);
        assert!(artifact.svg.contains("<svg"));
    }

    #[test]
    fn unknown_macro_profile_is_precise() {
        let error = NativeFormulaValidator::default()
            .render("x", Some("missing.profile"), MathStyle::Display)
            .expect_err("unknown profile must fail");
        assert!(error.contains("missing.profile"));
    }

    #[test]
    fn raster_artifact_is_deterministic_and_valid_png() {
        let native = NativeFormulaValidator::default();
        let first = native
            .render_png("\\frac{1}{2}", Some("math.default"), MathStyle::Display)
            .expect("first PNG");
        let second = native
            .render_png("\\frac{1}{2}", Some("math.default"), MathStyle::Display)
            .expect("second PNG");
        assert_eq!(first, second);
        assert!(first.starts_with(b"\x89PNG\r\n\x1a\n"));
    }

    #[test]
    fn overlay_is_deterministic_and_source_linked() {
        let native = NativeFormulaValidator::default();
        let first = native
            .render_overlay_svg("x^{2}", Some("math.default"), MathStyle::Display)
            .expect("first overlay");
        let second = native
            .render_overlay_svg("x^{2}", Some("math.default"), MathStyle::Display)
            .expect("second overlay");
        assert_eq!(first, second);
        assert!(first.contains("id=\"hit-regions\""));
        assert!(first.contains("data-node-id="));
        assert!(first.contains("data-source-fragment=\"^{2}\""));
    }
}

use egui::{Color32, Context, Pos2, RawInput};
use std::collections::BTreeSet;
use tutor_latex::{CapabilityReport, MathNodeKind, NodeId, SourceSpan, TooltipMetadata};
use tutor_renderer_ratex::{
    MathStyle, PedagogicalRegion, RasterExportOptions, RatexEguiRenderer, RatexSvgTestRenderer,
    RegionRect, SvgExportOptions,
};

#[test]
fn x_squared_parses_layouts_and_preserves_exact_exponent_fragment() {
    let source = r"x^{2}";
    let tree = tutor_latex::parse(source).expect("tutor parse");
    let exponent = tree
        .nodes
        .iter()
        .find(|node| node.original_fragment(&tree) == Some("^{2}"))
        .expect("script-fragment tutor node");
    assert!(matches!(exponent.kind, MathNodeKind::Group(_)));

    let mut renderer = RatexEguiRenderer::new();
    let layout = renderer
        .layout(&tree, MathStyle::Display)
        .expect("RaTeX layout");
    assert!(layout.metrics.width_em > 0.0);
    assert!(layout.metrics.total_height_em() > 0.0);
    assert_eq!(layout.item_mappings.len(), layout.display_item_count());
    assert!(
        layout
            .item_mappings
            .iter()
            .all(|mapping| mapping.node_id.is_some() ^ mapping.decorative)
    );

    let region = layout.region(exponent.id).expect("exponent hit region");
    assert_eq!(region.source_span, SourceSpan::new(1, source.len()));
    assert_eq!(region.metadata.tooltip.original_fragment, "^{2}");
    assert!(!region.display_item_indices.is_empty());
}

#[test]
fn smallest_preferred_hit_and_shift_choose_exponent_then_enclosing_scripts() {
    let source = r"x^{2}";
    let tree = tutor_latex::parse(source).unwrap();
    let exponent = tree
        .nodes
        .iter()
        .find(|node| node.original_fragment(&tree) == Some("^{2}"))
        .unwrap();
    let scripts = exponent.parent.expect("script wrapper parent");
    let mut renderer = RatexEguiRenderer::new();
    let layout = renderer.layout(&tree, MathStyle::Display).unwrap();
    let bounds = layout.region(exponent.id).unwrap().bounds;
    let point = Pos2::new(
        (bounds.min_x + bounds.max_x) / 2.0,
        (bounds.min_y + bounds.max_y) / 2.0,
    );
    assert_eq!(
        layout.hit_test_em(point, false).unwrap().node_id,
        exponent.id
    );
    assert_eq!(layout.hit_test_em(point, true).unwrap().node_id, scripts);
}

#[test]
fn summation_limits_and_nested_exponent_reveal_only_the_exact_fragment() {
    let source = r"\sum_{n=1}^{\infty} \frac{1}{n^{2}}";
    let tree = tutor_latex::parse(source).expect("summation tutor tree");
    let mut renderer = RatexEguiRenderer::new();
    let layout = renderer
        .layout(&tree, MathStyle::Display)
        .expect("summation layout");

    for fragment in [r"^{\infty}", r"^{2}"] {
        let region = layout
            .hit_regions
            .iter()
            .find(|region| region.metadata.tooltip.original_fragment == fragment)
            .unwrap_or_else(|| panic!("missing exact region `{fragment}`"));
        assert!(region.metadata.tooltip.display_name.contains("superscript"));
        assert_ne!(region.metadata.tooltip.original_fragment, source);
        let direct = layout
            .hit_test_em(rect_center(region.rectangles[0]), false)
            .expect("direct script hit");
        assert_eq!(direct.metadata.tooltip.original_fragment, fragment);
    }

    let exponent = layout
        .hit_regions
        .iter()
        .find(|region| region.metadata.tooltip.original_fragment == r"^{2}")
        .expect("denominator exponent");
    let enclosing = layout
        .hit_test_em(rect_center(exponent.rectangles[0]), true)
        .expect("enclosing scripted denominator");
    assert_eq!(enclosing.metadata.tooltip.original_fragment, r"n^{2}");
}

#[test]
fn multiline_alignment_keeps_relation_columns_and_direct_hits_row_local() {
    let source = r"\begin{align}x&=1\tag{1}\\y&=2\notag\end{align}";
    let tree = tutor_latex::parse(source).expect("align tutor tree");
    let mut renderer = RatexEguiRenderer::new();
    let layout = renderer
        .layout(&tree, MathStyle::Display)
        .expect("align layout");
    let mut relations = layout
        .hit_regions
        .iter()
        .filter(|region| region.metadata.tooltip.original_fragment == "=")
        .collect::<Vec<_>>();
    relations.sort_by_key(|region| region.source_span.start);
    assert_eq!(relations.len(), 2, "one mapped relation per row");
    assert!(
        (relations[0].bounds.min_x - relations[1].bounds.min_x).abs() < 1.0e-3,
        "relation alignment drifted: {:?}",
        relations
            .iter()
            .map(|region| region.bounds)
            .collect::<Vec<_>>()
    );
    assert!(
        (relations[0].bounds.min_y - relations[1].bounds.min_y).abs() > 0.1,
        "row baselines collapsed"
    );
    for relation in relations {
        let direct = layout
            .hit_test_em(rect_center(relation.rectangles[0]), false)
            .expect("direct relation hit");
        assert_eq!(direct.metadata.tooltip.original_fragment, "=");
        assert!(!direct.metadata.tooltip.original_fragment.contains(r"\\"));
    }
    assert!(layout.hit_regions.iter().any(|region| {
        region.metadata.tooltip.original_fragment == r"\tag{1}"
            && !region.display_item_indices.is_empty()
    }));
}

fn rect_center(rectangle: RegionRect) -> Pos2 {
    Pos2::new(
        (rectangle.min_x + rectangle.max_x) / 2.0,
        (rectangle.min_y + rectangle.max_y) / 2.0,
    )
}

#[test]
fn point_scaling_keeps_hit_geometry_aligned() {
    let source = r"x^{2}";
    let tree = tutor_latex::parse(source).unwrap();
    let exponent = tree
        .nodes
        .iter()
        .find(|node| node.original_fragment(&tree) == Some("^{2}"))
        .unwrap();
    let mut renderer = RatexEguiRenderer::new();
    let layout = renderer.layout(&tree, MathStyle::Display).unwrap();
    let bounds = layout.region(exponent.id).unwrap().bounds;
    let origin = Pos2::new(17.0, 23.0);

    for scale in [20.0, 40.0, 80.0] {
        let points = bounds.to_points(origin, scale);
        assert_eq!(
            layout
                .hit_test_points(points.center(), origin, scale, false)
                .unwrap()
                .node_id,
            exponent.id
        );
        assert!((points.width() - bounds.width() * scale).abs() < 1.0e-4);
        assert!((points.height() - bounds.height() * scale).abs() < 1.0e-4);
    }
}

#[test]
fn direct_egui_painter_consumes_every_display_item_as_vectors() {
    let tree = tutor_latex::parse(r"\frac{x^{2}}{1+y}").unwrap();
    let mut renderer = RatexEguiRenderer::new();
    let layout = renderer.layout(&tree, MathStyle::Display).unwrap();
    let context = Context::default();
    let mut report = None;
    let output = context.run_ui(RawInput::default(), |ui| {
        report = Some(
            renderer
                .paint(ui.painter(), Pos2::new(10.0, 10.0), &layout)
                .unwrap(),
        );
    });
    let report = report.unwrap();
    assert_eq!(report.display_items_painted, layout.display_item_count());
    assert!(report.meshes_painted > 0);
    let has_shapes = !output.shapes.is_empty();
    output.drop_without_applying_deltas();
    assert!(has_shapes);
    assert!(renderer.glyph_cache_len() > 0);
}

#[test]
fn themed_paint_preserves_geometry_mappings_and_hit_regions() {
    let tree = tutor_latex::parse(r"\frac{x^{2}}{1+y}").unwrap();
    let mut renderer = RatexEguiRenderer::new();
    let layout = renderer.layout(&tree, MathStyle::Display).unwrap();
    let before = layout.clone();
    let origin = Pos2::new(17.0, 23.0);
    let font_size = 48.0;
    let target = layout
        .hit_regions
        .iter()
        .find(|region| region.metadata.tooltip.original_fragment == r"^{2}")
        .expect("exponent hit region");
    let target_point = target.rectangles[0].to_points(origin, font_size).center();
    let expected_hit = layout
        .hit_test_points(target_point, origin, font_size, false)
        .expect("hit before paint")
        .clone();

    let context = Context::default();
    let mut report = None;
    let output = context.run_ui(RawInput::default(), |ui| {
        report = Some(
            renderer
                .paint_at_size_with_foreground(
                    ui.painter(),
                    origin,
                    &layout,
                    font_size,
                    Color32::from_rgb(241, 246, 255),
                )
                .unwrap(),
        );
    });
    output.drop_without_applying_deltas();

    assert_eq!(
        report.unwrap().display_items_painted,
        layout.display_item_count()
    );
    assert_eq!(layout.metrics, before.metrics);
    assert_eq!(layout.item_mappings, before.item_mappings);
    assert_eq!(layout.hit_regions, before.hit_regions);
    assert_eq!(layout.keyboard_regions, before.keyboard_regions);
    assert_eq!(
        layout
            .hit_test_points(target_point, origin, font_size, false)
            .expect("hit after paint"),
        &expected_hit
    );
}

#[test]
fn deterministic_svg_and_png_exports_use_the_verified_layout() {
    let mut renderer = RatexEguiRenderer::new();
    let layout = renderer
        .layout_source(
            r"\sqrt{\frac{a}{b}}",
            &[],
            MathStyle::Display,
            CapabilityReport::default(),
        )
        .unwrap();
    let svg_backend = RatexSvgTestRenderer;
    let first = svg_backend
        .render(&layout, SvgExportOptions::default())
        .unwrap();
    let second = svg_backend
        .render(&layout, SvgExportOptions::default())
        .unwrap();
    assert_eq!(first, second);
    assert!(first.starts_with("<svg"));
    assert!(first.contains("<path"));

    let png = layout.to_png(RasterExportOptions::default()).unwrap();
    assert_eq!(&png[..8], b"\x89PNG\r\n\x1a\n");
}

#[test]
fn advanced_renderer_fixtures_parse_layout_and_classify_every_item() {
    let fixtures = [
        r"\begin{aligned} x &= 1 \tag{1} \\ y &= 2 \notag \end{aligned}",
        r"\begin{align}x&=1\tag{1}\\y&=2\notag\end{align}",
        r"\begin{alignat}{2}x&=1&\qquad y&=2\end{alignat}",
        r"\begin{equation}\begin{split}a&=b+c\\&=d\end{split}\tag{E}\end{equation}",
        r"\begin{gather}a=b\\c=d\nonumber\end{gather}",
        r"T^{\mu}{}_{\nu},\qquad \nabla_{\mu}T^{\mu\nu}=0",
        r"\bra{\psi}\hat{H}\ket{\psi}",
        r"\ce{Fe^{2+} + 2e- -> Fe}",
        r"\pu{1.5e-3 mol//L}",
        r"\begin{prooftree}\AxiomC{P}\AxiomC{Q}\dashedLine\BinaryInfC{R}\end{prooftree}",
    ];
    let mut renderer = RatexEguiRenderer::new();
    let profiles = tutor_latex::MacroProfiles::builtin();
    for source in fixtures {
        let tree = if source.contains("\\bra") {
            tutor_latex::parse_with_profile(
                source,
                profiles.get("physics.quantum").expect("quantum profile"),
            )
        } else {
            tutor_latex::parse(source)
        }
        .unwrap_or_else(|diagnostics| panic!("fixture `{source}` tutor parse: {diagnostics:?}"));
        let layout = renderer
            .layout(&tree, MathStyle::Display)
            .unwrap_or_else(|error| panic!("fixture `{source}` failed: {error}"));
        assert!(layout.metrics.width_em > 0.0, "{source}");
        assert!(layout.metrics.total_height_em() > 0.0, "{source}");
        assert_eq!(layout.item_mappings.len(), layout.display_item_count());
        assert!(
            layout
                .item_mappings
                .iter()
                .all(|mapping| mapping.node_id.is_some() || mapping.decorative),
            "unclassified display item in `{source}`"
        );
    }
}

#[test]
fn quantum_macro_expansion_keeps_original_source_and_display_item_mapping() {
    let source = r"\bra{\psi}\hat{H}\ket{\phi}";
    let profiles = tutor_latex::MacroProfiles::builtin();
    let tree = tutor_latex::parse_with_profile(
        source,
        profiles.get("physics.quantum").expect("quantum profile"),
    )
    .expect("quantum tutor tree");
    assert_ne!(tree.original_source, tree.expanded_source);

    let mut renderer = RatexEguiRenderer::new();
    let layout = renderer
        .layout(&tree, MathStyle::Display)
        .expect("quantum layout");
    let mapped_macros = layout
        .hit_regions
        .iter()
        .flat_map(|region| &region.metadata.tooltip.provenance)
        .map(|provenance| provenance.macro_name.as_str())
        .collect::<BTreeSet<_>>();
    assert!(mapped_macros.contains(r"\bra"), "missing bra provenance");
    assert!(mapped_macros.contains(r"\ket"), "missing ket provenance");

    for region in &layout.hit_regions {
        assert_eq!(
            region.source_span.checked_slice(source),
            Ok(region.metadata.tooltip.original_fragment.as_str()),
            "region {:?} lost its exact original-source spelling",
            region.node_id
        );
        if let Some(expanded_span) = region.expanded_span {
            assert!(
                expanded_span.checked_slice(&tree.expanded_source).is_ok(),
                "region {:?} has an invalid expanded span",
                region.node_id
            );
        }
    }
    for mapping in &layout.item_mappings {
        if let Some(node_id) = mapping.node_id {
            assert!(
                layout.region(node_id).is_some_and(|region| {
                    region
                        .display_item_indices
                        .contains(&mapping.display_item_index)
                }),
                "display item {} is not owned by its declared hit region",
                mapping.display_item_index
            );
        } else {
            assert!(mapping.decorative, "unowned quantum ink is not decorative");
        }
    }
}

#[test]
fn chemistry_and_units_have_exact_domain_hit_regions() {
    let mut renderer = RatexEguiRenderer::new();
    for (source, fragments) in [
        (
            r"\ce{Fe^{2+} + 2e- -> Fe}",
            &["Fe", "^{2+}", "+", "2", "e-", "->"][..],
        ),
        (r"\pu{1.5e-3 mol//L}", &["1.5e-3", "mol", "//", "L"][..]),
    ] {
        let tree = tutor_latex::parse(source).expect("domain formula");
        let layout = renderer
            .layout(&tree, MathStyle::Display)
            .expect("domain layout");
        for fragment in fragments {
            assert!(
                layout.hit_regions.iter().any(|region| {
                    region.metadata.tooltip.original_fragment == *fragment
                        && !region.display_item_indices.is_empty()
                }),
                "{source} lacks an exact mapped region for {fragment}; got {:?}",
                layout
                    .hit_regions
                    .iter()
                    .map(|region| region.metadata.tooltip.original_fragment.as_str())
                    .collect::<Vec<_>>()
            );
        }
    }
}

#[test]
fn physical_constant_units_map_powers_after_scientific_notation() {
    let source = r"G=\pu{6.674e-11 m3 kg-1 s-2}";
    let tree = tutor_latex::parse(source).expect("physical constant");
    let mut renderer = RatexEguiRenderer::new();
    let layout = renderer
        .layout(&tree, MathStyle::Display)
        .expect("physical constant layout");

    for fragment in ["m", "3", "kg", "-1", "s", "-2"] {
        assert!(
            layout.hit_regions.iter().any(|region| {
                region.metadata.tooltip.original_fragment == fragment
                    && !region.display_item_indices.is_empty()
            }),
            "missing exact mapped region for `{fragment}`; got {:?}",
            layout
                .hit_regions
                .iter()
                .map(|region| region.metadata.tooltip.original_fragment.as_str())
                .collect::<Vec<_>>()
        );
    }
}

#[test]
fn scripted_base_keeps_its_own_region_next_to_spacing_commands() {
    let source = r"q_{7}\qquad 3";
    let tree = tutor_latex::parse(source).unwrap();
    let mut renderer = RatexEguiRenderer::new();
    let layout = renderer.layout(&tree, MathStyle::Display).unwrap();
    let base = tree
        .nodes
        .iter()
        .find(|node| node.original_fragment(&tree) == Some("q"))
        .unwrap();
    assert!(
        layout.region(base.id).is_some(),
        "regions: {:?}; mappings: {:?}; nodes: {:?}",
        layout
            .hit_regions
            .iter()
            .map(|region| (&region.metadata.tooltip.original_fragment, region.node_id))
            .collect::<Vec<_>>(),
        layout.item_mappings,
        tree.nodes
            .iter()
            .map(|node| {
                (
                    node.id,
                    node.parent,
                    node.kind.tag(),
                    node.original_fragment(&tree),
                )
            })
            .collect::<Vec<_>>()
    );
}

#[test]
fn cases_formula_classifies_every_visible_glyph() {
    let source = r"f(x)=\begin{cases}x^{2},&x\geq0\\-x,&x<0\end{cases}\qquad 12";
    let tree = tutor_latex::parse(source).unwrap();
    let mut renderer = RatexEguiRenderer::new();
    let layout = renderer.layout(&tree, MathStyle::Display).unwrap();
    assert!(
        layout
            .item_mappings
            .iter()
            .all(|mapping| mapping.node_id.is_some() || mapping.decorative),
        "mappings: {:?}; regions: {:?}; nodes: {:?}",
        layout.item_mappings,
        layout
            .hit_regions
            .iter()
            .map(|region| (&region.metadata.tooltip.original_fragment, region.node_id))
            .collect::<Vec<_>>(),
        tree.nodes
            .iter()
            .map(|node| (
                node.id,
                node.parent,
                node.kind.tag(),
                node.original_fragment(&tree)
            ))
            .collect::<Vec<_>>()
    );
}

#[test]
fn explicit_exponent_region_can_keep_marker_span_and_tag_only_ink() {
    let source = r"x^{2}";
    let region = PedagogicalRegion {
        node_id: NodeId(7),
        source_span: SourceSpan::new(1, 5),
        render_span: SourceSpan::new(3, 4),
        expanded_span: Some(SourceSpan::new(1, 5)),
        parent: None,
        depth: 1,
        pedagogical_priority: 20,
        keyboard_focusable: true,
        tooltip: TooltipMetadata {
            original_fragment: "^{2}".to_owned(),
            ..TooltipMetadata::default()
        },
    };
    let mut renderer = RatexEguiRenderer::new();
    let layout = renderer
        .layout_source(
            source,
            &[region],
            MathStyle::Display,
            CapabilityReport::default(),
        )
        .unwrap();
    assert_eq!(
        layout.region(NodeId(7)).unwrap().source_span,
        SourceSpan::new(1, 5)
    );
}

#[test]
fn region_rect_rejects_nonfinite_geometry() {
    assert!(RegionRect::new(0.0, 0.0, f32::NAN, 1.0).is_none());
    let mut renderer = RatexEguiRenderer::new();
    assert!(renderer.set_font_size_points(f32::INFINITY).is_err());
    assert!(renderer.set_font_size_points(0.0).is_err());
}

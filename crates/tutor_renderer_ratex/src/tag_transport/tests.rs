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

#[test]
fn adjacent_styled_symbols_keep_leaf_ownership() {
    let source = r"\mathrm{qx}";
    let make = |node_id: u32, parent: Option<u32>, start: usize, end: usize, depth: u16| {
        PedagogicalRegion {
            node_id: NodeId(node_id),
            source_span: SourceSpan::new(start, end),
            render_span: SourceSpan::new(start, end),
            expanded_span: Some(SourceSpan::new(start, end)),
            parent: parent.map(NodeId),
            depth,
            pedagogical_priority: 0,
            keyboard_focusable: true,
            tooltip: tutor_latex::TooltipMetadata::default(),
        }
    };
    let regions = [
        make(0, Some(2), 8, 9, 3),
        make(1, Some(2), 9, 10, 3),
        make(2, Some(3), 8, 10, 2),
        make(3, Some(4), 7, 11, 1),
        make(4, None, 0, 11, 0),
    ];
    let canonical = parse_layout(source, MathStyle::Display).unwrap();
    let owners = map_display_items(source, MathStyle::Display, &canonical, &regions).unwrap();
    assert!(owners.contains(&Some(NodeId(0))), "q: {owners:?}");
    assert!(owners.contains(&Some(NodeId(1))), "x: {owners:?}");
}

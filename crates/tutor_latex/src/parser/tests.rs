use super::*;
use crate::{BuiltinProfile, MathNodeKind, NodeKindTag};

#[test]
fn x_squared_has_exact_script_fragment_and_stable_links() {
    let tree = parse("x^{2}").expect("valid tree");
    tree.validate_links().expect("valid parent/child links");
    let scripts = tree
        .nodes
        .iter()
        .find(|node| node.kind.tag() == NodeKindTag::Scripts)
        .expect("scripts node");
    let MathNodeKind::Scripts { sup: Some(sup), .. } = scripts.kind else {
        panic!("expected superscript");
    };
    assert_eq!(
        tree.node(sup)
            .and_then(|node| node.original_fragment(&tree)),
        Some("^{2}")
    );
    assert_eq!(parse("x^{2}"), Ok(tree));
}

#[test]
fn broad_structures_are_tutor_owned() {
    let tree = parse("\\frac{1}{\\sqrt[n]{x}}+\\begin{pmatrix}a&b\\\\c&d\\end{pmatrix}")
        .expect("broad tree");
    let tags: Vec<_> = tree.nodes.iter().map(|node| node.kind.tag()).collect();
    assert!(tags.contains(&NodeKindTag::Fraction));
    assert!(tags.contains(&NodeKindTag::Radical));
    assert!(tags.contains(&NodeKindTag::Array));
}

#[test]
fn macro_nodes_retain_both_sources() {
    let profile = MacroProfile::builtin(BuiltinProfile::PhysicsQuantum);
    let tree = parse_with_profile("\\bra{ψ}", &profile).expect("macro tree");
    assert_eq!(tree.original_source, "\\bra{ψ}");
    assert!(tree.expanded_source.contains("\\langle"));
    assert!(tree.nodes.iter().any(|node| {
        node.expansion_provenance
            .iter()
            .any(|item| item.macro_name == "\\bra")
    }));
}

#[test]
fn chemistry_uses_its_domain_grammar_for_leading_isotope_scripts() {
    let tree = parse("\\ce{^{14}_{6}C -> ^{14}_{7}N + e-}").expect("chemistry tree");
    assert!(
        tree.nodes
            .iter()
            .any(|node| node.kind.tag() == NodeKindTag::Chemistry)
    );
    for fragment in ["^{14}", "_{6}", "C", "->", "N", "+", "e-"] {
        assert!(
            tree.nodes.iter().any(|node| {
                node.original_fragment(&tree) == Some(fragment)
                    && matches!(node.kind, MathNodeKind::Text(_))
            }),
            "missing exact chemistry node for {fragment}"
        );
    }
}

#[test]
fn chemistry_retains_unbraced_isotope_script_fragments() {
    let tree = parse(r"\ce{^4_2He}").expect("unbraced isotope scripts");
    for fragment in ["^4", "_2", "He"] {
        assert!(tree.nodes.iter().any(|node| {
            node.original_fragment(&tree) == Some(fragment)
                && matches!(node.kind, MathNodeKind::Text(_))
        }));
    }
}

#[test]
fn physical_units_split_values_products_quotients_and_units() {
    let tree = parse("\\pu{1.5e-3 mol//L}").expect("unit tree");
    for fragment in ["1.5e-3", "mol", "//", "L"] {
        assert!(
            tree.nodes.iter().any(|node| {
                node.original_fragment(&tree) == Some(fragment)
                    && matches!(node.kind, MathNodeKind::Text(_))
            }),
            "missing exact unit node for {fragment}"
        );
    }
}

#[test]
fn prime_runs_are_one_exact_superscript_fragment() {
    let tree = parse("z''").expect("prime shorthand");
    assert!(tree.nodes.iter().any(|node| {
        node.original_fragment(&tree) == Some("''")
            && matches!(node.kind, MathNodeKind::Text(ref text) if text == "''")
    }));
    assert!(tree.nodes.iter().any(|node| {
        matches!(node.kind, MathNodeKind::Scripts { sup: Some(_), .. })
            && node.original_fragment(&tree) == Some("z''")
    }));
}

#[test]
fn square_brackets_are_valid_scalable_delimiters() {
    let tree = parse(r"\left[x+y\right]").expect("square delimiters");
    assert!(tree.nodes.iter().any(|node| matches!(
        &node.kind,
        MathNodeKind::Delimited { left, right, .. } if left.0 == "[" && right.0 == "]"
    )));
}

#[test]
fn array_column_spec_is_structural_metadata_not_visible_cell_text() {
    let tree = parse(r"\begin{array}{lr}x&y\end{array}").expect("array");
    let array = tree
        .nodes
        .iter()
        .find_map(|node| match &node.kind {
            MathNodeKind::Array { alignment, .. } => Some(alignment),
            _ => None,
        })
        .expect("array node");
    assert_eq!(
        array,
        &[crate::ColumnAlignment::Left, crate::ColumnAlignment::Right]
    );
    assert!(!tree.nodes.iter().any(|node| {
        matches!(node.kind, MathNodeKind::Symbol(_))
            && matches!(node.original_fragment(&tree), Some("l" | "r"))
    }));
}

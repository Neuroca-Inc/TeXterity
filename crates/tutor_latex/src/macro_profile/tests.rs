use super::*;

#[test]
fn bra_retains_original_and_expanded_provenance() {
    let profile = MacroProfile::builtin(BuiltinProfile::PhysicsQuantum);
    let expanded = profile.expand("\\bra{ψ}").expect("bounded expansion");
    assert_eq!(expanded.expanded, "\\left\\langle ψ \\right|");
    assert_eq!(
        expanded.original_span_for(SourceSpan::new(0, 12)),
        SourceSpan::new(0, 8)
    );
    let psi = expanded.expanded.find('ψ').expect("expanded argument");
    let provenance = expanded.provenance_for(SourceSpan::new(psi, psi + 'ψ'.len_utf8()));
    assert_eq!(provenance[0].macro_name, "\\bra");
    assert_eq!(provenance[0].invocation_span, SourceSpan::new(0, 8));
}

#[test]
fn nested_argument_macros_expand_deterministically() {
    let profile = MacroProfile::builtin(BuiltinProfile::PhysicsQuantum);
    let first = profile.expand("\\bra{\\ket{ψ}}").expect("nested expansion");
    let second = profile.expand("\\bra{\\ket{ψ}}").expect("nested expansion");
    assert_eq!(first, second);
    assert!(!first.expanded.contains("\\bra"));
    assert!(!first.expanded.contains("\\ket"));
    assert!(
        first
            .segments
            .iter()
            .any(|segment| segment.provenance.len() == 2)
    );
}

#[test]
fn braket_accepts_the_standard_single_body_spelling() {
    let profile = MacroProfile::builtin(BuiltinProfile::PhysicsQuantum);
    let expanded = profile
        .expand("\\braket{\\phi|\\psi}")
        .expect("single body braket expansion");
    assert_eq!(
        expanded.expanded,
        "\\left\\langle \\phi|\\psi \\right\\rangle"
    );
}

#[test]
fn executable_primitives_are_rejected_from_profiles() {
    let error = MacroProfile::new(
        "bad.profile",
        1,
        [MacroDefinition::new("\\bad", 1, "\\input{#1}")],
        MacroLimits::default(),
    )
    .expect_err("file access must be forbidden");
    assert!(matches!(error, MacroProfileError::ForbiddenCommand { .. }));
}

#[test]
fn expansion_commands_must_be_native_registry_entries() {
    let error = MacroProfile::new(
        "bad.unknown",
        1,
        [MacroDefinition::new("\\bad", 1, "\\mystery{#1}")],
        MacroLimits::default(),
    )
    .expect_err("unknown expansion commands must be rejected");
    assert!(matches!(
        error,
        MacroProfileError::UnapprovedExpansionCommand { .. }
    ));
}

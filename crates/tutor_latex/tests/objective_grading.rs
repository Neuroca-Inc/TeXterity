use tutor_latex::{
    CapabilityRegistry, DiagnosticCode, GradeMatch, Grader, GradingRequest, NodeSelector,
    SourceRequirement, Strictness, grade,
};

fn root_selector() -> NodeSelector {
    NodeSelector::new("path:").expect("root selector")
}

#[test]
fn ordinary_reconstruction_keeps_benign_grouping_equivalence() {
    assert!(grade("{x+z}", "x+z", Strictness::Learning).accepted);
    assert!(grade("x^{2}", "x^2", Strictness::Learning).accepted);
}

#[test]
fn exact_source_rejects_additional_outer_math_delimiters() {
    let canonical = r"{x+z}";
    for learner in [r"${x+z}$", r"\({x+z}\)", r"\[{x+z}\]"] {
        assert!(
            !grade(canonical, learner, Strictness::ExactSource).accepted,
            "exact-source transcription must reject wrapper {learner}"
        );
    }
    assert!(grade(canonical, canonical, Strictness::ExactSource).accepted);
}

#[test]
fn explicit_group_objective_rejects_an_ungrouped_counterfactual() {
    let mut request = GradingRequest::new("{x+z}", "x+z");
    request
        .source_requirements
        .push(SourceRequirement::ExplicitGroup {
            skill: "syntax.braces".to_owned(),
            selector: NodeSelector::new("kind:group#0").expect("group selector"),
            label: "Group x+z with explicit braces".to_owned(),
        });

    let result = Grader.grade(&request);
    assert!(!result.accepted);
    let diagnostic = result.diagnostics.first().expect("objective diagnostic");
    assert_eq!(diagnostic.code, DiagnosticCode::SourceObjectiveMissing);
    assert_eq!(
        diagnostic.learner_span.map(|span| (span.start, span.end)),
        Some((0, 3))
    );
    assert!(diagnostic.expected_node.is_some());

    request.learner = "{x+z}".to_owned();
    assert!(Grader.grade(&request).accepted);
}

#[test]
fn explicit_group_must_have_the_selected_canonical_body() {
    let mut request = GradingRequest::new("{x+z}", "x+{z}");
    request
        .source_requirements
        .push(SourceRequirement::ExplicitGroup {
            skill: "syntax.braces".to_owned(),
            selector: NodeSelector::new("kind:group#0").expect("first group"),
            label: "Group x+z".to_owned(),
        });

    let result = Grader.grade(&request);
    assert!(!result.accepted);
    assert_eq!(
        result.diagnostics.first().map(|diagnostic| diagnostic.code),
        Some(DiagnosticCode::SourceObjectiveMissing)
    );
}

#[test]
fn normal_reconstruction_ignores_ambiguous_explicit_spacing() {
    for canonical in [
        r"x\,y",
        r"x\:y",
        r"x\;y",
        r"x\!y",
        r"x\quad y",
        r"x\qquad y",
        r"x\thinspace y",
    ] {
        assert!(
            grade(canonical, "xy", Strictness::Learning).accepted,
            "{canonical} should not be mandatory in normal reconstruction"
        );
    }
}

#[test]
fn spacing_objective_requires_the_named_raw_command() {
    let mut request = GradingRequest::new(r"x\qquad y", "xy");
    request
        .source_requirements
        .push(SourceRequirement::Command {
            skill: "spacing.qquad".to_owned(),
            selector: NodeSelector::new("command:qquad#0").expect("qquad command selector"),
            command: r"\qquad".to_owned(),
            label: "Use \\qquad between x and y".to_owned(),
            minimum: 1,
        });

    let result = Grader.grade(&request);
    assert!(!result.accepted);
    assert_eq!(
        result.diagnostics.first().map(|diagnostic| diagnostic.code),
        Some(DiagnosticCode::SourceObjectiveMissing)
    );

    request.learner = r"x\qquad y".to_owned();
    assert!(Grader.grade(&request).accepted);
}

#[test]
fn moving_a_required_spacing_command_does_not_satisfy_its_anchor() {
    let mut request = GradingRequest::new(r"x\quad y", r"\quad xy");
    request
        .source_requirements
        .push(SourceRequirement::Command {
            skill: "spacing.quad".to_owned(),
            selector: NodeSelector::new("command:quad#0").expect("quad command selector"),
            command: r"\quad".to_owned(),
            label: "Put \\quad between x and y".to_owned(),
            minimum: 1,
        });

    assert!(!Grader.grade(&request).accepted);
    request.learner = r"x\quad y".to_owned();
    assert!(Grader.grade(&request).accepted);
}

#[test]
fn repeated_identical_groups_are_checked_at_the_selected_position() {
    let mut first = GradingRequest::new("{x}+{x}", "x+{x}");
    first
        .source_requirements
        .push(SourceRequirement::ExplicitGroup {
            skill: "syntax.braces".to_owned(),
            selector: NodeSelector::new("kind:group#0").expect("first group"),
            label: "Group the first x".to_owned(),
        });
    assert!(!Grader.grade(&first).accepted);

    let mut second = GradingRequest::new("{x}+{x}", "{x}+x");
    second
        .source_requirements
        .push(SourceRequirement::ExplicitGroup {
            skill: "syntax.braces".to_owned(),
            selector: NodeSelector::new("kind:group#1").expect("second group"),
            label: "Group the second x".to_owned(),
        });
    assert!(!Grader.grade(&second).accepted);

    second.learner = "x+{x}".to_owned();
    assert!(Grader.grade(&second).accepted);
}

#[test]
fn control_symbol_spacing_commands_are_counted_exactly() {
    let mut request = GradingRequest::new(r"x\,y", r"x\,y");
    request
        .source_requirements
        .push(SourceRequirement::Command {
            skill: "spacing.thin".to_owned(),
            selector: root_selector(),
            command: r"\,".to_owned(),
            label: "Use a thin space".to_owned(),
            minimum: 1,
        });
    assert!(Grader.grade(&request).accepted);

    request.learner = "xy".to_owned();
    assert!(!Grader.grade(&request).accepted);
}

#[test]
fn source_command_minimum_is_enforced() {
    let mut request = GradingRequest::new(r"x\qquad y\qquad z", r"x\qquad yz");
    request
        .source_requirements
        .push(SourceRequirement::Command {
            skill: "spacing.qquad".to_owned(),
            selector: root_selector(),
            command: r"\qquad".to_owned(),
            label: "Use two double-quad spaces".to_owned(),
            minimum: 2,
        });
    assert!(!Grader.grade(&request).accepted);

    request.learner = r"x\qquad y\qquad z".to_owned();
    assert!(Grader.grade(&request).accepted);
}

#[test]
fn environment_objective_rejects_a_structurally_authored_alternative() {
    let canonical = r"\begin{matrix}x\end{matrix}";
    let alternative = r"\begin{pmatrix}x\end{pmatrix}";
    let mut request = GradingRequest::new(canonical, alternative);
    request.accepted_alternatives.push(alternative.to_owned());
    request
        .source_requirements
        .push(SourceRequirement::Environment {
            skill: "environment.matrix".to_owned(),
            selector: NodeSelector::new("kind:array#0").expect("array selector"),
            environment: "matrix".to_owned(),
            label: "Use the matrix environment".to_owned(),
            minimum: 1,
        });

    let result = Grader.grade(&request);
    assert!(!result.accepted);
    assert_eq!(
        result.diagnostics.first().map(|diagnostic| diagnostic.code),
        Some(DiagnosticCode::SourceObjectiveMissing)
    );

    request.learner = canonical.to_owned();
    let result = Grader.grade(&request);
    assert!(result.accepted);
    assert_eq!(result.matched, Some(GradeMatch::Canonical));
}

#[test]
fn mismatch_diagnostics_skip_nonessential_spacing_nodes() {
    let result = grade(r"x\qquad y", "xz", Strictness::Learning);
    assert!(!result.accepted);
    let diagnostic = result.diagnostics.first().expect("localized mismatch");
    assert!(diagnostic.message.contains('y'));
    assert!(diagnostic.message.contains('z'));
    assert!(!diagnostic.message.contains("qquad"));
}

#[test]
fn reviewed_visual_command_aliases_are_learning_equivalent() {
    for (canonical, learner) in [
        (r"a\leq b", r"a\le b"),
        (r"a\geq b", r"a\ge b"),
        (r"a\neq b", r"a\ne b"),
        (r"a\to b", r"a\rightarrow b"),
        (r"p\land q", r"p\wedge q"),
        (r"p\lor q", r"p\vee q"),
        (r"\lVert x\rVert", r"\Vert x\Vert"),
        (r"x\notag", r"x\nonumber"),
    ] {
        let mut request = GradingRequest::new(canonical, learner);
        request.command_aliases = CapabilityRegistry::builtin().learning_aliases();
        assert!(
            Grader.grade(&request).accepted,
            "{canonical} and {learner} should share a reviewed learning alias"
        );
    }

    let mut product = GradingRequest::new(r"a\cdot b", r"a\times b");
    product.command_aliases = CapabilityRegistry::builtin().learning_aliases();
    assert!(!Grader.grade(&product).accepted);

    let mut exact = GradingRequest::new(r"x\notag", r"x\nonumber");
    exact.command_aliases = CapabilityRegistry::builtin().learning_aliases();
    exact.strictness = Strictness::ExactSource;
    assert!(!Grader.grade(&exact).accepted);
}

#[test]
fn scalable_and_fixed_delimiter_spellings_are_structurally_equivalent() {
    for (scalable, fixed) in [
        (r"\left|x\right|", r"|x|"),
        (r"\left(x+1\right)", r"(x+1)"),
        (r"a+\left|b\right|", r"a+|b|"),
        (r"\left[\frac{a}{b}\right]", r"[\frac{a}{b}]"),
        (r"\left\lVert x\right\rVert", r"\lVert x\rVert"),
        (r"\sqrt{\left|q\right|}", r"\sqrt{|q|}"),
        (
            r"\sqrt[4]{x}\qquad \sqrt{\left|u\right|}",
            r"\sqrt[4]{x}\sqrt{|u|}",
        ),
    ] {
        assert!(
            grade(scalable, fixed, Strictness::Learning).accepted,
            "{scalable} and {fixed} should have the same delimiter structure"
        );
        assert!(grade(fixed, scalable, Strictness::Learning).accepted);
    }
}

#[test]
fn delimiter_source_objective_still_requires_left_and_right_commands() {
    let mut request = GradingRequest::new(r"\left|x\right|", r"|x|");
    let selector = NodeSelector::new("kind:delimited#0").expect("delimited selector");
    request
        .source_requirements
        .push(SourceRequirement::Command {
            skill: "delimiters.scalable".to_owned(),
            selector: selector.clone(),
            command: r"\left".to_owned(),
            label: "Use \\left for the opening delimiter".to_owned(),
            minimum: 1,
        });
    request
        .source_requirements
        .push(SourceRequirement::Command {
            skill: "delimiters.scalable".to_owned(),
            selector,
            command: r"\right".to_owned(),
            label: "Use \\right for the closing delimiter".to_owned(),
            minimum: 1,
        });

    assert!(!Grader.grade(&request).accepted);
    request.learner = r"\left|x\right|".to_owned();
    assert!(Grader.grade(&request).accepted);
}

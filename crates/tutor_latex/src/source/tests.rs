use super::*;

#[test]
fn exact_utf8_spans_are_byte_ranges() {
    let scanned = scan("α^β").expect("valid scan");
    assert_eq!(scanned.tokens()[0].span, SourceSpan::new(0, 2));
    assert_eq!(scanned.tokens()[1].span, SourceSpan::new(2, 3));
    assert_eq!(scanned.tokens()[2].span, SourceSpan::new(3, 5));
    assert_eq!(scanned.fragment(scanned.tokens()[2].span), Ok("β"));
}

#[test]
fn control_words_symbols_rows_and_environments_are_distinct() {
    let scanned = scan("\\alpha\\,\\\\\\begin{align}&\\end{align}").expect("valid scan");
    assert!(
        matches!(scanned.tokens()[0].kind, TokenKind::ControlWord(ref name) if name == "alpha")
    );
    assert!(matches!(
        scanned.tokens()[1].kind,
        TokenKind::ControlSymbol(',')
    ));
    assert!(matches!(scanned.tokens()[2].kind, TokenKind::RowSeparator));
    assert!(
        matches!(scanned.tokens()[3].kind, TokenKind::BeginEnvironment(ref name) if name == "align")
    );
    assert!(matches!(scanned.tokens()[4].kind, TokenKind::AlignmentTab));
    assert!(
        matches!(scanned.tokens()[5].kind, TokenKind::EndEnvironment(ref name) if name == "align")
    );
}

#[test]
fn brace_error_is_localized() {
    let scanned = scan("\\frac{1{2}").expect("recoverable scan");
    let diagnostic = scanned.diagnostics().first().expect("brace diagnostic");
    assert_eq!(diagnostic.code, DiagnosticCode::UnclosedOpeningBrace);
    assert_eq!(diagnostic.learner_span, Some(SourceSpan::new(5, 6)));
}

#[test]
fn configured_byte_and_nesting_bounds_are_enforced() {
    let byte_limited = SourceScanner::new(ScanLimits {
        max_input_bytes: 3,
        ..ScanLimits::default()
    });
    let byte_error = byte_limited
        .scan("αβ")
        .expect_err("four UTF-8 bytes exceed limit");
    assert_eq!(
        byte_error.first().map(|item| item.code),
        Some(DiagnosticCode::InputTooLong)
    );

    let depth_limited = SourceScanner::new(ScanLimits {
        max_nesting_depth: 2,
        ..ScanLimits::default()
    });
    let depth_error = depth_limited
        .scan("{{{x}}}")
        .expect_err("depth exceeds limit");
    assert_eq!(
        depth_error.first().map(|item| item.code),
        Some(DiagnosticCode::NestingTooDeep)
    );
}

#![forbid(unsafe_code)]

use proptest::prelude::*;
use tutor_latex::{
    BuiltinProfile, LatexParser, MacroProfile, NormalizationOptions, SourceScanner, normalize,
};

proptest! {
    #![proptest_config(ProptestConfig::with_cases(512))]

    #[test]
    fn scanner_and_parser_never_panic_on_arbitrary_utf8(source in any::<String>()) {
        let bounded: String = source.chars().take(2_048).collect();
        let _ = SourceScanner::default().scan(&bounded);
        let _ = LatexParser::default().parse(&bounded);
    }

    #[test]
    fn every_scanned_span_is_a_valid_utf8_slice(source in any::<String>()) {
        let bounded: String = source.chars().take(2_048).collect();
        if let Ok(scanned) = SourceScanner::default().scan(&bounded) {
            for token in scanned.tokens() {
                prop_assert!(token.span.start <= token.span.end);
                prop_assert!(token.span.end <= bounded.len());
                prop_assert!(bounded.get(token.span.start..token.span.end).is_some());
            }
        }
    }

    #[test]
    fn successful_normalization_is_idempotent(source in any::<String>()) {
        let bounded: String = source.chars().take(512).collect();
        let options = NormalizationOptions::default();
        if let Ok(first) = normalize(&bounded, &options) {
            let second = normalize(&first.source, &options)
                .expect("a successfully normalized source remains valid");
            prop_assert_eq!(first.source, second.source);
            prop_assert_eq!(first.structural_key, second.structural_key);
        }
    }

    #[test]
    fn built_in_macro_expansion_is_deterministic(source in any::<String>()) {
        let bounded: String = source.chars().take(512).collect();
        let profile = MacroProfile::builtin(BuiltinProfile::PhysicsQuantum);
        prop_assert_eq!(profile.expand(&bounded), profile.expand(&bounded));
    }
}

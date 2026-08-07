#![no_main]
#![forbid(unsafe_code)]

use libfuzzer_sys::fuzz_target;
use tutor_renderer_ratex::{MathStyle, RatexEguiRenderer};

fuzz_target!(|source: &str| {
    if let Ok(tree) = tutor_latex::parse(source) {
        let mut renderer = RatexEguiRenderer::new();
        let _ = renderer.layout(&tree, MathStyle::Display);
    }
});

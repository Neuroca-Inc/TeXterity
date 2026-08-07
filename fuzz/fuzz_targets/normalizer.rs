#![no_main]
#![forbid(unsafe_code)]

use libfuzzer_sys::fuzz_target;
use tutor_latex::{NormalizationOptions, normalize};

fuzz_target!(|source: &str| {
    let _ = normalize(source, &NormalizationOptions::default());
});

#![no_main]
#![forbid(unsafe_code)]

use libfuzzer_sys::fuzz_target;

fuzz_target!(|source: &str| {
    let _ = tutor_latex::parse(source);
});

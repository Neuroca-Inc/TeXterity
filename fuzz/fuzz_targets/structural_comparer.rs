#![no_main]
#![forbid(unsafe_code)]

use libfuzzer_sys::fuzz_target;
use tutor_latex::{Grader, GradingRequest};

fuzz_target!(|source: &str| {
    let request = GradingRequest::new(r"\sum_{n=1}^{\infty}\frac{1}{n^{2}}", source);
    let _ = Grader.grade(&request);
});

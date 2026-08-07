#![forbid(unsafe_code)]

use std::hint::black_box;
use std::time::{Duration, Instant};

use egui::pos2;
use tutor_latex::{Grader, GradingRequest, parse};
use tutor_renderer_ratex::{MathStyle, RatexEguiRenderer};

fn measure(iterations: u32, mut operation: impl FnMut()) -> Duration {
    let started = Instant::now();
    for _ in 0..iterations {
        operation();
    }
    started.elapsed() / iterations
}

fn main() {
    const TYPICAL_SOURCE: &str = r"\sum_{n=1}^{\infty}\frac{1}{n^{2}}";
    const COMPLEX_SOURCE: &str = r"\begin{aligned}G_{\mu\nu}+\Lambda g_{\mu\nu}&=8\pi G T_{\mu\nu}\\\nabla_{\mu}T^{\mu\nu}&=0\end{aligned}";

    let typical_parse_average = measure(500, || {
        black_box(
            parse(black_box(TYPICAL_SOURCE))
                .unwrap_or_else(|diagnostics| panic!("benchmark fixture failed: {diagnostics:?}")),
        );
    });
    let complex_parse_average = measure(250, || {
        black_box(
            parse(black_box(COMPLEX_SOURCE))
                .unwrap_or_else(|diagnostics| panic!("benchmark fixture failed: {diagnostics:?}")),
        );
    });
    let grading_request = GradingRequest::new(r"x^{2}", r"x^2");
    let grade_average = measure(500, || {
        let result = Grader.grade(black_box(&grading_request));
        assert!(
            result.accepted,
            "benchmark equivalence fixture must grade equal"
        );
        black_box(result);
    });

    let typical = parse(TYPICAL_SOURCE)
        .unwrap_or_else(|diagnostics| panic!("benchmark fixture failed: {diagnostics:?}"));
    let complex = parse(COMPLEX_SOURCE)
        .unwrap_or_else(|diagnostics| panic!("benchmark fixture failed: {diagnostics:?}"));
    let mut renderer = RatexEguiRenderer::new();

    let typical_average = measure(200, || {
        black_box(
            renderer
                .layout(black_box(&typical), MathStyle::Display)
                .unwrap_or_else(|error| panic!("typical layout failed: {error}")),
        );
    });
    let complex_average = measure(100, || {
        black_box(
            renderer
                .layout(black_box(&complex), MathStyle::Display)
                .unwrap_or_else(|error| panic!("complex layout failed: {error}")),
        );
    });
    let layout = renderer
        .layout(&complex, MathStyle::Display)
        .unwrap_or_else(|error| panic!("hit-test fixture failed: {error}"));
    let hit_average = measure(100_000, || {
        black_box(layout.hit_test_em(black_box(pos2(0.5, 0.5)), false));
    });

    println!("typical parse average: {typical_parse_average:?}");
    println!("complex parse average: {complex_parse_average:?}");
    println!("normalize/structural compare average: {grade_average:?}");
    println!("typical layout average: {typical_average:?}");
    println!("complex layout average: {complex_average:?}");
    println!("hit-test average: {hit_average:?}");
    assert!(
        typical_parse_average < Duration::from_millis(2),
        "typical parse exceeded the 2 ms budget"
    );
    assert!(
        typical_average < Duration::from_millis(8),
        "typical layout exceeded the 8 ms budget"
    );
    assert!(
        complex_average < Duration::from_millis(30),
        "complex layout exceeded the 30 ms budget"
    );
    assert!(
        hit_average < Duration::from_micros(200),
        "hit testing exceeded the 0.2 ms budget"
    );
}

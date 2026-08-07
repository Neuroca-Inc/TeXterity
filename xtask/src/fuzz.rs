//! Bounded deterministic arbitrary-UTF-8 smoke testing.

use std::panic::{AssertUnwindSafe, catch_unwind};

use anyhow::Result;
use tutor_latex::{Strictness, grade, parse, scan};
use tutor_renderer_ratex::{MathStyle, RatexEguiRenderer};

/// Work completed by the built-in fuzz smoke gate.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct FuzzReport {
    pub cases: usize,
    pub parsed: usize,
    pub laid_out: usize,
}

/// Runs a deterministic property corpus without requiring `cargo-fuzz`.
///
/// Parser errors and typed renderer errors are expected. A panic, non-finite
/// successful layout, or mapping-count drift fails the gate.
pub fn run(generated_cases: usize) -> Result<FuzzReport> {
    let fixed = fixed_cases();
    let mut sources = fixed;
    let mut random = SmokeRandom::new(0x5445_5874_6572_6974);
    sources.extend((0..generated_cases).map(|_| random.source()));
    let mut report = FuzzReport {
        cases: sources.len(),
        ..FuzzReport::default()
    };
    let mut renderer = RatexEguiRenderer::new();
    for (index, source) in sources.into_iter().enumerate() {
        let result = catch_unwind(AssertUnwindSafe(|| {
            let _ = scan(&source);
            let parsed = parse(&source);
            let _ = grade(&source, &source, Strictness::Learning);
            let Ok(tree) = parsed else {
                return Ok((false, false));
            };
            let layout = renderer.layout(&tree, MathStyle::Display);
            let Ok(layout) = layout else {
                return Ok((true, false));
            };
            let metrics = layout.metrics;
            if ![
                metrics.width_em,
                metrics.height_em,
                metrics.depth_em,
                metrics.baseline_em,
            ]
            .into_iter()
            .all(f32::is_finite)
            {
                anyhow::bail!("successful layout returned non-finite metrics");
            }
            if layout.display_item_count() != layout.item_mappings.len() {
                anyhow::bail!("successful layout returned incomplete display-item mapping");
            }
            if layout
                .hit_regions
                .iter()
                .any(|region| !region.bounds.is_finite())
            {
                anyhow::bail!("successful layout returned non-finite hit geometry");
            }
            Ok((true, true))
        }));
        match result {
            Ok(Ok((parsed, laid_out))) => {
                report.parsed += usize::from(parsed);
                report.laid_out += usize::from(laid_out);
            }
            Ok(Err(error)) => {
                anyhow::bail!("fuzz-smoke case {index} failed: {error}; source={source:?}");
            }
            Err(payload) => {
                let message = payload
                    .downcast_ref::<&str>()
                    .copied()
                    .or_else(|| payload.downcast_ref::<String>().map(String::as_str))
                    .unwrap_or("non-string panic payload");
                anyhow::bail!("fuzz-smoke case {index} panicked: {message}; source={source:?}");
            }
        }
    }
    Ok(report)
}

fn fixed_cases() -> Vec<String> {
    vec![
        String::new(),
        "\\".to_owned(),
        "{".to_owned(),
        "}".to_owned(),
        "\\frac{1{2}".to_owned(),
        "\\begin{matrix}a&b\\\\c&d".to_owned(),
        "x^{2}".to_owned(),
        "λ_{世界}^{∞}".to_owned(),
        "\0\u{7f}\u{80}\u{202e}\u{10ffff}".to_owned(),
        "{".repeat(129) + &"}".repeat(129),
        "x".repeat(16_385),
    ]
}

#[derive(Clone, Copy, Debug)]
struct SmokeRandom(u64);

impl SmokeRandom {
    const fn new(seed: u64) -> Self {
        Self(seed)
    }

    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0
    }

    fn source(&mut self) -> String {
        const SYNTAX: &[char] = &[
            '\\', '{', '}', '^', '_', '$', '&', '\n', ' ', '#', '%', '[', ']', 'a', 'x', '0', '9',
            '+', '-', '=', ',', ';', 'λ', '∞', '界', '\u{301}', '\0', '\u{202e}',
        ];
        let length = usize::try_from(self.next() % 257).unwrap_or(256);
        let mut source = String::new();
        for _ in 0..length {
            if self.next().is_multiple_of(4) {
                let scalar = u32::try_from(self.next() % 0x11_0000).unwrap_or(0xfffd);
                source.push(char::from_u32(scalar).unwrap_or('\u{fffd}'));
            } else {
                let index = usize::try_from(self.next()).unwrap_or(0) % SYNTAX.len();
                source.push(SYNTAX[index]);
            }
        }
        source
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn deterministic_smoke_covers_typed_failures_and_successes() {
        let report = run(128).expect("bounded arbitrary UTF-8 must not panic");
        assert_eq!(report.cases, 128 + fixed_cases().len());
        assert!(report.parsed > 0);
        assert!(report.laid_out > 0);
    }
}

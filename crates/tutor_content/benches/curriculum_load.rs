#![forbid(unsafe_code)]

use std::hint::black_box;
use std::time::{Duration, Instant};

use tutor_content::{ContentCatalog, ScanFormulaValidator};

fn main() {
    let iterations = 50_u32;
    let started = Instant::now();
    for _ in 0..iterations {
        let catalog = ContentCatalog::built_in().unwrap_or_else(|error| {
            panic!("built-in catalog benchmark fixture failed to load: {error}")
        });
        catalog
            .validate(&ScanFormulaValidator)
            .unwrap_or_else(|report| {
                panic!("built-in catalog benchmark fixture failed validation: {report:?}")
            });
        black_box(catalog);
    }
    let average = started.elapsed() / iterations;
    println!("full curriculum load and structural validation average: {average:?}");
    assert!(
        average < Duration::from_millis(500),
        "curriculum load and validation exceeded the 500 ms budget"
    );
}

# Native Rust LaTeX Typing Game Specification Package

This package specifies a native Rust desktop tutor for learning to type LaTeX used in advanced mathematics and physics. It preserves the reference interaction where hovering a rendered construct reveals the exact source fragment that produced it.

The specification now requires a real native Rust renderer stack rather than a small custom formula renderer:

- `eframe` + `egui` for the desktop UI;
- the RaTeX crate family for production parsing, layout, and display-list generation;
- a tutor-owned adapter for source spans, stable node IDs, hover hit regions, grading, and diagnostics;
- optional Tectonic integration for controlled full-document validation and later document-authoring lessons;
- no JavaScript, webview, CDN, or required system TeX installation.

## Start here

1. [`LATEX_TYPING_GAME_ARCHITECTURE_AND_ENGINEERING_SPEC.md`](LATEX_TYPING_GAME_ARCHITECTURE_AND_ENGINEERING_SPEC.md)  
   Complete product, architecture, renderer, language, persistence, testing, and release specification.

2. [`docs/REVISION_1.1_NOTES.md`](docs/REVISION_1.1_NOTES.md)  
   Concise record of the advanced-coverage and required-renderer changes.

3. [`docs/ADVANCED_COVERAGE_MATRIX.md`](docs/ADVANCED_COVERAGE_MATRIX.md)  
   Explicit release coverage for graduate mathematics, quantum mechanics, field theory, relativity, continuum physics, chemistry notation, and scientific units.

4. [`docs/RENDERER_EVALUATION.md`](docs/RENDERER_EVALUATION.md)  
   Why RaTeX is the primary renderer, and where `katex-rs`, `pulldown-latex`, `iced_math`, and Tectonic fit.

5. [`docs/IMPLEMENTATION_ROADMAP.md`](docs/IMPLEMENTATION_ROADMAP.md)  
   Ordered vertical slices and exit gates.

6. [`docs/ACCEPTANCE_TESTS.md`](docs/ACCEPTANCE_TESTS.md)  
   Product-level behavior and advanced-coverage gates.

7. Architecture decisions:
   - [`ADR-001-native-rust-egui.md`](docs/ADR-001-native-rust-egui.md)
   - [`ADR-002-structured-latex-ast-rendering.md`](docs/ADR-002-structured-latex-ast-rendering.md)
   - [`ADR-003-local-first-storage.md`](docs/ADR-003-local-first-storage.md)
   - [`ADR-004-ratex-primary-renderer.md`](docs/ADR-004-ratex-primary-renderer.md)

## Non-negotiable architecture decisions

- Native desktop application written in Rust.
- `eframe` plus `egui` UI.
- RaTeX is the required production math parser and renderer, isolated behind `tutor_renderer_ratex`.
- No Electron, Tauri, browser shell, JavaScript runtime, webview, or CDN dependency.
- Offline-first with bundled math fonts.
- Source spans and tutor node IDs connect source, renderer layout, hover hints, guides, grading, and diagnostics.
- Graduate mathematics and physics notation is a v1 release requirement.
- Arbitrary TeX programming and every CTAN package are not promised.
- Optional Tectonic support is feature-gated for full-document validation, not used per keystroke.
- SQLite progress storage with migrations and export/import.

## First implementation target

The first working slice teaches `x^{2}` but uses the final renderer architecture:

- lesson loaded from content files;
- tutor source scanner records original spans;
- RaTeX parses and lays out the expression;
- the display list is painted in `egui`;
- hover over the exponent reveals `^{2}`;
- `x^2` and `x^{2}` are both accepted in Learning strictness;
- the attempt persists across restart;
- tests cover the full path.

The project must prove this source-to-layout mapping before expanding into the advanced coverage corpus.
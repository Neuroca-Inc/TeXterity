# ADR-004: RaTeX is the primary native math renderer

**Status:** Accepted  
**Date:** 2026-08-06

## Context

The application must render notation used in graduate mathematics and physics, remain native and offline, avoid JavaScript and webviews, and expose geometry suitable for per-construct hover hints.

## Decision

Use the RaTeX crate family as the required production parser, layout engine, and display-list generator. Isolate it in `tutor_renderer_ratex`.

Use:

- `ratex-parser` for the production math parse tree;
- `ratex-layout` for TeX-style layout;
- `ratex-types` for the display list;
- `ratex-svg` for deterministic vector fixtures;
- `ratex-render` when raster fixtures or cached thumbnails are useful;
- bundled KaTeX-compatible fonts for offline operation.

The application shall paint the RaTeX display list through `egui` and extend the pipeline with tutor node IDs and exact source spans.

## Supporting roles

- `katex-rs`: differential parser and compatibility oracle; not the desktop painter because its output is HTML/MathML.
- `pulldown-latex`: optional MathML export and parser comparison.
- Tectonic: optional controlled full-document compiler and validation oracle; never the per-keystroke renderer.
- `iced_math`: not selected because it is Iced-specific and its published subset is much smaller than the required advanced coverage.

## Dependency controls

- Pin all RaTeX crates to one compatible release set.
- Hide all upstream types behind tutor-owned DTOs.
- Maintain at least 500 advanced renderer corpus formulas.
- Require reviewed golden diffs for upgrades.
- Permit a minimal pinned patch for source spans and opaque tutor node IDs.
- Record exact renderer and font versions in exported diagnostics.

## Consequences

The project gains broad native rendering without building TeX layout from first principles. The main engineering work becomes integration, source mapping, grading, curriculum, diagnostics, and UI rather than reimplementing mathematical typography.
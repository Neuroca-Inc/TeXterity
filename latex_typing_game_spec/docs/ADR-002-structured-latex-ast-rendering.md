# ADR-002: Source spans and tutor node IDs drive hints and grading

**Status:** Accepted, revised  
**Date:** 2026-08-06

## Context

The defining feature is hovering a rendered construct to reveal the exact LaTeX source that created it. A flat bitmap or unannotated SVG does not preserve a reliable pedagogical mapping. Grading and rendering must also agree about expression structure.

The product now targets advanced mathematics and physics, so implementing a small independent TeX layout engine would create both a coverage ceiling and a large maintenance burden.

## Decision

Use two connected representations:

1. A tutor-owned source model retaining exact original spans, stable node IDs, macro-expansion provenance, pedagogical grouping, and grading semantics.
2. RaTeX parse and layout structures for production mathematical typesetting.

The `tutor_renderer_ratex` adapter shall carry each tutor node ID through lowering, layout, display-list generation, and hit-region extraction. Hover text is always taken from the original canonical source span.

## Invariants

1. Every rendered pedagogical region maps to one tutor syntax node.
2. Every tutor node retains its original canonical source span.
3. Macro-expanded nodes retain both original and expanded provenance.
4. Hover text is extracted from canonical source, not recreated by the renderer.
5. Grading compares normalized tutor syntax trees, not pixels.
6. A built-in exercise cannot ship unless rendering, hit regions, guides, grading, and diagnostics all support its syntax.

## Consequences

- The project uses a real renderer library without surrendering tutor semantics to it.
- A narrow RaTeX patch or fork is permitted if upstream APIs do not expose enough node or layout metadata.
- The renderer adapter is a first-class subsystem with compatibility tests.
- Flat SVG or PNG remains useful for golden tests and export, but is not the semantic source of hover regions.

## Rejected alternatives

### Handwrite the full production math renderer

Rejected because graduate mathematics and physics coverage would make rendering the dominant project and duplicate mature layout work.

### Compile every prompt with Tectonic

Rejected for the live learning loop because full TeX compilation is heavier, serialized, and does not directly expose source-node hit geometry.

### Render HTML or MathML in a webview

Rejected because the application is required to remain a native Rust desktop application without a browser shell or JavaScript runtime.

### String equality grading

Rejected because harmless forms such as `x^2` and `x^{2}` should be accepted in ordinary learning mode.

### Mathematical algebra equivalence

Rejected because it could accept an expression that is mathematically equal while failing to teach the requested LaTeX construct.
# Revision 1.1 Notes: Advanced Coverage and Renderer Decision

Revision 1.1 closes two ambiguities in the original specification.

## 1. Advanced mathematics and physics are required scope

Desktop v1.0 is not limited to introductory arithmetic or a small demonstration grammar. The release gate requires the ordinary notation used across graduate mathematics and physics, including:

- AMS-style and multiline mathematics;
- analysis, algebra, topology, geometry, logic, and number theory;
- tensor calculus and general relativity;
- quantum mechanics and quantum field theory;
- classical, continuum, statistical, plasma, and astrophysical notation;
- chemistry expressions and scientific units;
- proof trees and structured derivations.

The normative details are in [`ADVANCED_COVERAGE_MATRIX.md`](ADVANCED_COVERAGE_MATRIX.md).

“Advanced coverage” does not mean unrestricted TeX execution or automatic support for every CTAN package. TikZ, arbitrary package loading, file I/O, shell escape, and general TeX programming are outside the live tutor renderer unless a later controlled document track explicitly implements them.

## 2. A Rust rendering library is mandatory

The production implementation shall use the RaTeX crate family, not a handwritten limited renderer:

- `ratex-parser`;
- `ratex-layout`;
- `ratex-types`;
- `ratex-svg`;
- optional `ratex-render` for raster fixtures and caches;
- `ratex-katex-fonts` or an audited bundled equivalent.

The tutor paints RaTeX's display list in `egui`. A tutor-owned adapter adds exact original source spans, stable node IDs, hover regions, grading metadata, and diagnostics.

Other libraries have bounded supporting roles:

- `katex-rs` is a differential KaTeX compatibility oracle because its direct output is HTML and MathML;
- `pulldown-latex` supports MathML export and parser comparison;
- Tectonic is an optional, asynchronous full-document validator and preview backend, never the per-keystroke math renderer.

## 3. Coverage is enforced, not asserted

A construct counts as supported only when all of the following work:

1. parsing;
2. visual layout and painting;
3. source-span preservation;
4. hover-region mapping;
5. guide extraction;
6. answer grading;
7. useful diagnostics;
8. regression fixtures.

The release requires at least 500 advanced renderer corpus formulas and prevents lesson content from loading when it declares an unsupported capability.

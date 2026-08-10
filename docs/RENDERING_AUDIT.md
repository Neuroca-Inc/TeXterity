# Renderer and Golden Audit (1.1.0)

## Result

The native tutor-tree -> RaTeX layout/display-list -> tutor-owned mapping pipeline remains the authoritative rendering path. The audit found no formula-layout, glyph, clipping, or macro-expansion visual defect and introduced no renderer workaround.

It found one semantic mapping defect and two release-baseline defects:

1. In `G=\pu{6.674e-11 m3 kg-1 s-2}`, the `kg-1` exponent had no source-linked hit region. The mhchem transport counted the `-1` prefix in scientific notation (`e-11`) as an earlier unit-power occurrence because both were preceded by an alphabetic character. The correction now recognizes a power only after a boundary-delimited unit name, so scientific exponents cannot shift unit-power ownership. A focused regression covers `m3`, `kg-1`, and `s-2` together.
2. `.gitignore` excluded `tests/golden/renderer/*`, so the complete local baseline contained 573 files while Git tracked none. A clean checkout therefore could not run the golden check.
3. The reviewed manifest recorded adapter `1.0.0` after the workspace moved to `1.1.0`. A clean regeneration proved that all 572 visual artifacts were byte-identical and that `renderer.adapter` was the only changed JSON field.

The ignore rule was removed, the reviewed baseline was made trackable, and mismatch reporting now prints byte counts, SHA-256 digests, the first differing byte, and exact JSON paths such as `$.renderer.adapter`.

## Review coverage

The reviewed baseline contains:

- 500 deterministic per-formula SVGs;
- 36 family-representative PNGs;
- 36 matching hit-region overlay SVGs; and
- one versioned manifest.

All 36 curriculum families were inspected, including grouping and scripts, fractions and radicals, scalable delimiters, matrices/cases/alignment, advanced operators and tensors, quantum profile macros, QFT, chemistry, and physical units. Load-bearing representatives included:

- `{u+q}`, `u^{2}`, `\frac{u}{q}`, and `\left(\frac{u}{q}\right)`;
- `\begin{matrix}u&q\\1&5\end{matrix}` and the corresponding cases/aligned fixtures;
- `T^{\mu}{}_{\nu}`, `\bra{\psi}`, `[\hat{x},\hat{p}]=i\hbar`, and the QFT path-integral fixture;
- `\ce{Fe^{2+} + 2e- -> Fe}` and `\pu{1.5e-3 mol//L}`.

Automated inspection found non-transparent ink in every family PNG, with a minimum eight-pixel inset from the canvas edge. The 36 overlays contain 913 item-level rectangles; every rectangle lies within its SVG view box. Visual contact-sheet review found no collisions, missing glyphs, baseline collapse, delimiter truncation, or canvas clipping.

## Regression contract

The renderer contract tests cover deterministic vector/raster export, exact source fragments, smallest/deepest hit selection, scaled point mapping, aligned-row ownership, themed foreground painting without geometry mutation, chemistry/unit domain regions, and classification of advanced fixtures. Dedicated regressions prove that `\bra`/`\ket` expansion provenance returns to exact original-source regions, every mapped display item is owned by its declared hit region, and unit powers remain mapped when a physical-unit expression begins with scientific notation.

The golden gate is intentionally byte-exact. Any future difference must be regenerated deliberately, visually reviewed across the affected family PNG/overlay pair, and committed with the updated manifest. Adapter or upstream-version drift is reported separately from visual drift by the field-aware manifest diagnostic.

## Baseline identity evidence

Before the reviewed 1.1.0 manifest update, the aggregate SHA-256 over the sorted 572 visual filenames and bytes was `938e495e171b5b337302264890b316a6820a034cee9e6bd5ddcded86582a9a44`. The only generated difference from the existing baseline was `renderer.adapter: 1.0.0 -> 1.1.0`; visual differences: zero.

The final content-integrated baseline changes only the two content-addressed formula SVGs for `corpus.494` and `corpus.495`, which now exercise `\pu` for the authored physical constants. Both were visually reviewed after rasterization: exponents, products, reciprocal units, baselines, and insets are intact. The final aggregate visual-set SHA-256 is `fa5b4105860b13a1662778772cedc598a681c7bb24b0e6aecaa266e664607beb`; `manifest.json` is `fd406d0f5573e0947e6f9ecb9061b406e8c0b3583a56b46b131fde4aedf6b778`.

## Upstream maintenance status

The pinned RaTeX/resvg font path currently includes `ttf-parser` and
`rustybuzz`, whose 2026 RustSec notices mark them unmaintained but identify no
vulnerability and provide no safe upgrade. `deny.toml` records narrow advisory
exceptions for `RUSTSEC-2026-0192` and `RUSTSEC-2026-0206`; all other
advisories remain denied. Removing those exceptions requires an audited RaTeX
or resvg migration followed by the full renderer corpus, mapping, and visual
golden review described above.

# Native Renderer Support Policy

TeXterity 1.1 pins the RaTeX parser, layout, display-list, and bundled KaTeX
font crates to `0.1.14`. Production math never uses a webview, bitmap prompt,
system TeX command, or network fallback.

Every built-in formula must pass one path:

1. bounded scanning and tutor parsing;
2. exact source spans and stable tutor node IDs;
3. bounded curriculum macro expansion where declared;
4. RaTeX layout and display-list generation;
5. item ownership or an explicit decorative classification;
6. source-linked pointer and keyboard hit regions;
7. direct egui vector painting; and
8. deterministic SVG conformance output.

The app's themed paint path replaces only exact default-black visible ink with
the active theme foreground. Authored non-default colors are preserved, and the
replacement occurs after layout, so display-list order, geometry, source spans,
ownership tags, and hit regions remain identical. The existing color-preserving
paint API remains authoritative for corpus and SVG conformance work.

The release corpus covers 500 reviewed formulas across all normative families.
`cargo xtask verify --release` rejects missing mappings, non-finite geometry,
unsupported live capabilities, externally linked SVG, failed negative grading
controls, or an incomplete quantity. Renderer upgrades require regenerating and
reviewing the golden manifest; changing the pinned version alone is not an
accepted upgrade.

The optional Tectonic document backend is intentionally absent from the v1
workspace. No ordinary lesson, grading action, or startup path depends on it.

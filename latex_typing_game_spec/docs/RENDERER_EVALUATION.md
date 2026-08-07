# Rust LaTeX Renderer Evaluation

## Decision

Use RaTeX as the primary production math engine.

## Comparison

| Option | Output | Native desktop fit | Advanced coverage | Hover/source mapping fit | Role |
|---|---|---:|---:|---:|---|
| RaTeX | DisplayList, PNG, SVG, PDF | Strong | Broad KaTeX-aligned math, `mhchem`, units, proof trees | Best available foundation; adapter or small patch still required | Production renderer |
| `katex-rs` | HTML + MathML | Weak without HTML/MathML painter | Broad KaTeX target | Parser comparison possible, final layout is web markup | Differential oracle |
| `pulldown-latex` | Event stream + MathML | Weak without MathML painter | Useful but not the selected full surface | Events are useful, but native geometry is absent | Export and parser comparison |
| `iced_math` | Iced widget + SVG | Requires changing UI framework | Published pre-1.0 subset is too small | Iced-specific | Not selected |
| Tectonic | PDF from full TeX/LaTeX | Heavy for live prompts | Broad document/package compatibility | Poor direct source-to-hit mapping | Optional document validator |
| Handwritten OpenType-MATH renderer | Native geometry | Strong | Coverage must be built manually | Excellent if fully implemented | Rejected as primary |

## Why not use HTML or MathML directly?

`egui` does not include an HTML/CSS or MathML layout engine. Choosing an HTML/MathML-only renderer would require a webview, a browser engine, or another major layout subsystem. That conflicts with the native Rust requirement and still does not automatically solve tutor-specific source mapping.

## Why not Tectonic for every prompt?

Tectonic is a full document engine. It is appropriate for validating controlled full-document lessons, but it compiles to PDF and serializes engine execution. It does not expose the per-node geometry needed for immediate hover teaching. It is therefore optional and asynchronous.

## RaTeX integration risk

RaTeX is young and pre-1.0. The specification manages that risk by pinning the whole crate family, isolating it behind one adapter, maintaining a large conformance corpus, and permitting a minimal source-span/node-ID patch if upstream metadata is insufficient.
# Advanced coverage status

The release gate treats **supported** as a complete tutor path: bounded parse,
source spans, structural grading, RaTeX layout, native vector paint, item
ownership, pointer and keyboard regions, guide extraction, negative controls,
and a reviewed corpus fixture. Parse-only support does not satisfy this table.

| Normative family | Lesson evidence | Status | Fallback policy |
|---|---|---|---|
| Grouping and scripts | `foundation.grouping`, `.superscript`, `.subscript` | Native | Reject unknown script syntax |
| Fractions and roots | `foundation.fractions`, `.roots` | Native | Reject malformed arity |
| Operators and limits | `foundation.operators` | Native | No textual imitation |
| Delimiters | `foundation.delimiters` | Native | Reject unmatched delimiters |
| Relations and arrows | `foundation.relations` | Native | Only authored aliases grade equal |
| Accents and alphabets | `foundation.accents` | Native | Unsupported accents are diagnosed |
| Text, spacing, styles | `intermediate.text-spacing` | Native | Whitespace equivalence follows strictness |
| Matrices | `intermediate.matrices` | Native | Dimension and size limits apply |
| Arrays and cases | `intermediate.cases` | Native | Invalid column specs are rejected |
| Multiline equations and numbering | `intermediate.aligned` | Native | `align`, `alignat`, `equation`/`split`, `gather`, `tag`, `tag*`, `notag`, and `nonumber` stay local |
| Proof trees | `intermediate.aligned` | Native | The reviewed bussproofs subset has no document-mode fallback |
| Analysis and derivatives | `intermediate.derivatives`, `.integrals`, `.series` | Native | Semantic conveniences must bounded-expand |
| Probability and optimization | `intermediate.probability`, `.optimization` | Native | No computer-algebra equivalence |
| Sets and logic | `advanced-math.sets-logic` | Native | Directional relations remain distinct |
| Algebra and categories | `advanced-math.algebra`, `.categories` | Native | Diagram graphics are excluded |
| Number theory | `advanced-math.number-theory` | Native | Unsupported package commands are rejected |
| Manifolds and forms | `advanced-math.manifolds`, `.forms` | Native | Semantic wrappers must bounded-expand |
| Topology and homology | `advanced-math.topology` | Native | No commutative-diagram renderer |
| Functional analysis | `advanced-math.functional` | Native | No inferred mathematical equivalence |
| Transforms and special functions | `advanced-math.special` | Native | Registry-only named operators |
| Tensor calculus | `advanced-physics.tensors` | Native | Index order and variance grade structurally |
| Relativity | `advanced-physics.relativity` | Native | No package loading |
| Quantum states | `advanced-physics.quantum-states` | Bounded macro-expanded | `physics.quantum` profile only |
| Quantum operators and QFT | `advanced-physics.quantum-operators`, `.qft` | Native plus bounded macros | Unknown physics macros are rejected |
| Classical fields | `advanced-physics.classical` | Native | No external solver |
| Continuum and statistical physics | `advanced-physics.continuum` | Native | No unit inference |
| Chemistry | `advanced-physics.chemistry` | Native RaTeX mhchem | Unsupported reaction syntax is rejected |
| Physical units and astrophysics | `advanced-physics.units` | Native | SI aliases require declared expansion |

`tools/authored_formulas.py` contains 504 explicit reviewed structures across the
36 lesson families. The checked-in `content/corpus/renderer.toml` selects 500
distinct formulas from that bank; it does not synthesize coverage by appending
numeric suffixes. Every lesson uses all 14 of its distinct structures before its
seven authored mixed-review exercises. `content/tests/negative_controls.toml`
contains 100 distinct structural counterexamples. `cargo xtask verify --release`
proves these assets against the pinned implementation and enforces the release
quantities, metadata, source uniqueness, vector painting, and exact hit mapping.

Arbitrary packages, TikZ/PGF, assignments, conditionals, file I/O, shell escape,
and runtime-defined macros are explicitly unsupported in live math. The optional
Tectonic document backend is not compiled into v1, so it cannot become a hidden
fallback or startup dependency.

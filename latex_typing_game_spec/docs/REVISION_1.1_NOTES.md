# Revision 1.1 Notes: Advanced Coverage, Learning Contract, and Release Hardening

Revision 1.1 closes ambiguities in the original specification and records the
remediation contracts required for the 1.1.0 native desktop release.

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

## 4. Prompt observability is an explicit content contract

Grading strictness does not define what a learner can know from a prompt. Every
exercise shall therefore declare exactly one prompt contract:

1. `VisualReconstruction` shows rendered mathematics and accepts source that
   reproduces the intended structure under the reviewed learning equivalences.
   It shall not credit a skill whose required evidence exists only in source.
2. `SyntaxObjective` teaches otherwise hidden source syntax. It shall provide a
   learner-visible instruction plus one or more typed `SourceRequirement` values
   for explicit groups, commands, or environments. Each requirement shall name
   the credited skill and resolve a selector against the canonical tutor tree.
   Any overlay used to locate the objective is presentation-only and shall be
   distinguishable from mathematical ink.
3. `ExactSource` is a deliberate transcription drill. It shall display the
   canonical source, use exact-source strictness, and remain outside Challenge,
   Endless, and scored pool selection. Added outer math wrappers are source and
   shall not be stripped before exact comparison.

Each skill shall separately declare `VisibleStructure` or `SourceObjective`
evidence. Content validation shall reject visual reconstruction that credits
source-only evidence, missing or unresolved requirements, requirement types that
do not match their selected canonical nodes, alternatives that bypass the stated
objective, and contract/strictness/mode contradictions.

The built-in 1.1.0 catalog keeps all 36 lesson families and 756 exercises. Its
prompt-contract distribution is 588 `VisualReconstruction`, 160
`SyntaxObjective`, and 8 `ExactSource` exercises. Exact-source drills are limited
to Tutorial, Learning, and Focus, so scored modes do not become canonical-string
guessing games.

## 5. Grading and mastery follow the advertised objective

Ordinary structural comparison continues to ignore nonessential explicit groups
and ambiguous spacing and accepts reviewed aliases and benign forms such as
`x^2` and `x^{2}` when those spellings are not the lesson objective.

For `SyntaxObjective`, a structural match is necessary but not sufficient. The
grader shall also prove every typed source requirement at the canonical
selector's corresponding learner position or interval. A required group, command,
or environment moved to an unrelated but visually similar location does not
satisfy the objective. An unmet requirement yields a localized diagnostic, the
answer is not accepted, and the target skill receives no independent correct
attempt or mastery credit.

The generated negative-control corpus shall include a typed target-skill
counterfactual for every `SourceObjective` skill. The verification gate shall
accept each canonical answer, reject its valid but objective-omitting alteration,
and fail when any declared source-objective skill lacks coverage.

## 6. Product acceptance exercises the actual native UI

Reducer- and runtime-level tests remain necessary but are not sufficient evidence
for the core learning journey. Native egui acceptance coverage shall drive a fresh
profile through lesson selection, tutorial brief, fragment completion, production,
formula hover, real multiline editor input, UI submission, visible feedback,
persisted attempt/mastery state, and advancement.

Representative UI cases shall cover all three prompt contracts and include visible
syntax, grouping, spacing, environment syntax, advanced mathematics, chemistry,
physical units, and advanced quantum notation. For notation-profile macros, hover
and the inspector shall preserve the exact original authored fragment while also
making the expanded primitive available. A brace-free grouping counterfactual
shall be rejected through the UI without independent `syntax.braces` mastery.

## 7. Renderer goldens require semantic and visual review

The renderer baseline consists of 500 formula SVGs, 36 representative PNGs, 36
matching hit-region overlays, and one versioned manifest. These files shall be
tracked and checked byte-for-byte. A golden mismatch shall report byte counts,
SHA-256 digests, the first differing byte, and exact manifest JSON paths so that
metadata drift is distinguishable from a visual change.

The reviewed 1.1.0 manifest failure was stale adapter metadata (`1.0.0` versus
`1.1.0`): all original 572 visual artifacts were byte-identical. The audit also
found a separate source-ownership defect in physical units after scientific
notation; the `e-11` exponent was being counted as a unit-power occurrence and
shifted later power mappings. Boundary-aware unit recognition corrects that
general case, and the focused regression covers `m3`, `kg-1`, and `s-2` together.
No formula-specific layout offset or renderer replacement is admitted by this
revision.

## 8. Cargo metadata is the single package-version authority

`cargo xtask release-version` shall validate platform metadata and print the Cargo
workspace package version used by Linux, macOS, and Windows packaging. Shell and
PowerShell package scripts shall obtain the version from that command; neither may
carry a fallback release number.

When `TEXTERITY_VERSION` is supplied, it is an equality assertion only. An empty or
stale value shall fail before packaging instead of selecting a different artifact
version. Release verification, release compilation, staged self-checks, archives,
installers, and checksum names therefore share the same Cargo-owned version.

# Changelog

All notable changes to TeXterity are documented here.

## 1.1.0 - 2026-08-07

- Rebuilt the native interface around a restrained dark TeXterity palette, IBM
  Plex typography, Lucide icons, and the real embedded application logo.
- Replaced the top navigation bar with a contextual, persistent collapsible rail
  and a temporary drawer at compact widths.
- Reduced the primary learning journey to Home → Choose a lesson → Tutorial or
  Practice, with authored curriculum ordering and readable prerequisite names.
- Unified Tutorial explanation and demonstration into a lesson brief while
  preserving the required fragment and production gates.
- Reworked every session into a formula-first workbench with theme-correct math
  ink, a fixed inspector and feedback region, one Hint drawer, and a multiline
  source editor with line numbers, lightweight highlighting, and diagnostic spans.
- Changed editor defaults to `Ctrl+Enter` for check and `Ctrl+Shift+Enter` for
  check-and-continue; plain `Enter` now inserts a newline. Existing valid custom
  bindings survive migration, while unsafe or duplicate chords are rejected.
- Added mode-aware results, direct lesson actions, focused Practice setup,
  searchable reference details, readable achievement requirements, and segmented
  Progress views.
- Added dark-first defaults, persistent rail preference, reduced-motion behavior,
  visible keyboard focus, accessible icon names, grouped Settings with Apply and
  Cancel, and reviewed route/session snapshots through 200% scale.
- Formalized three prompt contracts independent of grading strictness:
  `VisualReconstruction` accepts reviewed structural equivalents,
  `SyntaxObjective` identifies and locates source-only syntax, and `ExactSource`
  explicitly presents the canonical spelling being transcribed.
- Made source-syntax mastery objective-aware. A structurally matching answer must
  also demonstrate each selected brace, command, or environment requirement before
  the exercise is accepted or independent mastery is awarded; ordinary exercises
  continue to accept benign forms such as `x^2` and `x^{2}`.
- Regenerated all 756 exercises from the authoring generator as 588 visual
  reconstructions, 160 syntax objectives, and 8 deliberately mode-limited exact
  source drills. Build validation now rejects hidden source objectives, unresolved
  selectors, incompatible alternatives, and invalid exact-source mode use.
- Added typed target-skill counterfactuals for every source-objective skill to the
  100-control corpus, plus real egui flows for grouping, spacing, environments,
  advanced mathematics, chemistry, units, and original-source quantum hover.
- Audited and checked in the complete 573-file renderer baseline. The reviewed
  manifest drift was adapter metadata only (`1.0.0` to `1.1.0`) across the original
  572 byte-identical visual artifacts; field-aware diagnostics now distinguish
  metadata, formatting, and visual changes.
- Corrected physical-unit source ownership after scientific notation so unit
  powers retain their exact hit regions, with focused mapping and golden coverage.
- Made Cargo workspace metadata the single package-version authority on Linux and
  Windows. `TEXTERITY_VERSION`, when supplied, is now an equality assertion and
  can no longer silently select the stale `1.0.0` fallback.
- Preserved scoring, timing, prerequisites, curriculum order, selection,
  persistence schema, authored advanced scope, and the native RaTeX rendering
  architecture while deliberately correcting the learning, grading, and generated
  content contracts above.

## 1.0.0

- Native Rust desktop application and cross-platform release recipes.
- Source-linked RaTeX formula rendering and structural LaTeX grading.
- Tutorial, Learning, Challenge, Endless, and Focus Practice modes.
- Offline curriculum, command reference, achievements, and local progress storage.
- Responsive 100–200% accessibility layouts, optional native feedback sounds,
  and privacy-preserving diagnostics export.
- Reproducible content, architecture, fuzz-smoke, supply-chain, benchmark, and
  packaged-binary release gates.

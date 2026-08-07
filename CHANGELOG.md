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
- Kept scoring, timing, prerequisites, mastery, selection, grading, content,
  persistence schema, and source-to-renderer mapping behavior unchanged.

## 1.0.0

- Native Rust desktop application and cross-platform release recipes.
- Source-linked RaTeX formula rendering and structural LaTeX grading.
- Tutorial, Learning, Challenge, Endless, and Focus Practice modes.
- Offline curriculum, command reference, achievements, and local progress storage.
- Responsive 100–200% accessibility layouts, optional native feedback sounds,
  and privacy-preserving diagnostics export.
- Reproducible content, architecture, fuzz-smoke, supply-chain, benchmark, and
  packaged-binary release gates.

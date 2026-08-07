# Build Agent Handoff

Implement Milestone 0 and Milestone 1 only. The eventual product must cover graduate mathematics and physics, but the first proof is one complete source-to-renderer-to-hover path.

## Mandatory constraints

- Native Rust desktop application using `eframe` and `egui`.
- No Tauri, Electron, JavaScript, webview, browser shell, or network dependency.
- RaTeX is the production parser/layout engine from the first slice.
- All RaTeX imports are confined to `tutor_renderer_ratex`.
- First-party crates use `#![forbid(unsafe_code)]`.
- Tutor-owned source scanner preserves exact original spans.
- Stable tutor node IDs map source nodes to RaTeX layout/display items and hover regions.
- SQLite persistence through a repository abstraction.
- Complete files, not patch fragments.
- Tests accompany each subsystem.

## First vertical slice

Implement:

1. Home screen.
2. Session screen.
3. One lesson loaded from TOML.
4. One expression: `x^{2}`.
5. Source scanner for characters, braces, and caret with exact spans.
6. Tutor AST nodes for symbol, group, and superscript.
7. RaTeX parser and layout adapter.
8. RaTeX DisplayList painted through `egui`.
9. Hit regions for `x` and `^{2}` linked to tutor node IDs.
10. Hover tooltip with exact canonical fragment.
11. Input, submit, normalization, and structural comparison.
12. Persistence of the attempt and lesson completion.
13. Unit and integration tests.

## Required proof before expanding

Demonstrate that:

- hovering the exponent reveals exactly `^{2}`;
- `x^2` and `x^{2}` both pass;
- `x_2` fails with a useful diagnostic;
- every painted item is mapped or explicitly decorative;
- restart preserves completion;
- domain and renderer-adapter tests run without a GUI;
- the app works with networking disabled.

Do not build a custom production TeX renderer. Do not implement achievements, adaptive selection, the Tectonic document backend, or the broad curriculum until this proof passes.
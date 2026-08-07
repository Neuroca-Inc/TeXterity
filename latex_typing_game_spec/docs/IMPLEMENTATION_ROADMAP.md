# Implementation Roadmap

Each phase ends in a working application. The final target is a native Rust tutor covering graduate mathematics and physics notation.

## Phase 0: Repository and renderer proof

### Deliverables

- Cargo workspace with `tutor_app`, `tutor_core`, `tutor_latex`, `tutor_renderer_ratex`, `tutor_content`, `tutor_storage`, and `xtask`.
- Rust edition and minimum supported Rust version pinned.
- Formatting, Clippy, tests, rustdoc, license, and vulnerability checks in CI.
- `#![forbid(unsafe_code)]` in first-party crates.
- Native `eframe` window displaying a home screen.
- Pinned RaTeX release set.
- Non-GUI test that parses `x^{2}`, lays it out, and obtains a display list.

### Exit test

```text
cargo fmt --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo run -p tutor_app
```

The window launches without a webview or network access, and the renderer proof uses RaTeX rather than a handwritten production layout engine.

## Phase 1: First complete learning slice

### Supported content

- one expression: `x^{2}`;
- original source spans;
- tutor node IDs;
- RaTeX parsing, layout, and `egui` painting.

### Deliverables

- source scanner;
- tutor AST adapter;
- hit regions for `x` and `^{2}`;
- hover tooltip;
- answer input;
- normalized structural comparison;
- one TOML lesson;
- one persisted attempt.

### Exit test

A fresh user launches the app, opens the lesson, hovers the exponent, sees `^{2}`, enters either `x^2` or `x^{2}`, receives a correct result, restarts, and sees the lesson marked complete.

## Phase 2: Tutor language and compatibility layer

### Deliverables

- original and expanded source spans;
- bounded macro profiles;
- RaTeX AST adaptation;
- command and capability registry;
- typed parser errors;
- source-localized diagnostics;
- strictness modes;
- property tests and fuzz targets.

### Exit test

All canonical fixtures preserve correct source spans, safe macros terminate within bounds, and invalid generated input does not panic.

## Phase 3: Advanced native renderer integration

### Deliverables

- direct RaTeX DisplayList to `egui` painter;
- bundled fonts;
- node ID propagation through layout;
- exact hover geometry;
- SVG golden backend;
- keyboard formula-region navigation;
- generated capability manifest;
- first 150 advanced corpus formulas.

### Exit test

All fixtures render at 100%, 150%, and 200% scale with aligned hit regions. A renderer upgrade cannot alter output or mapping without a reviewed golden diff.

## Phase 4: Full session system

### Deliverables

- Tutorial Mode;
- Learning Mode;
- Challenge Mode;
- Endless Mode;
- Focus Practice;
- deterministic exercise selector;
- mastery and review scheduling;
- session results and progress views;
- challenge records and achievements.

### Exit test

Fixed-seed simulations produce stable exercise sequences and mastery results. Hint use invalidates clean challenge records correctly.

## Phase 5: Graduate mathematics and physics curriculum

### Deliverables

- at least 36 lessons;
- at least 750 exercises;
- at least 250 reference entries;
- at least 20 timed challenges;
- all tracks in `ADVANCED_COVERAGE_MATRIX.md`;
- at least 500 renderer corpus formulas;
- content-authoring guide and validator.

### Exit test

`cargo xtask validate-content` reports zero errors, every matrix row has fixtures, every formula maps all pedagogical nodes, and no built-in exercise relies on validation-only or unsupported syntax.

## Phase 6: Optional document track backend

### Deliverables

- feature-gated `tutor_document_tectonic`;
- pinned local Tectonic bundle;
- controlled document fixture wrapper;
- PDF preview and diagnostic extraction;
- no network or shell escape.

### Exit test

Document fixtures compile offline, disabling the feature removes the dependency, and ordinary math lessons behave identically.

## Phase 7: Persistence and release hardening

### Deliverables

- complete schema migrations;
- rolling backup before migration;
- progress export/import;
- corrupt-database recovery path;
- Linux packages;
- Windows installer;
- macOS bundle when signing is available;
- clean-machine offline smoke tests;
- accessibility and performance audits;
- release checksums and changelog.

### Exit test

The packaged application installs and completes advanced lessons on a clean machine with networking disabled.
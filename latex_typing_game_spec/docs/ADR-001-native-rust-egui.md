# ADR-001: Native Rust desktop UI with eframe/egui

**Status:** Accepted  
**Date:** 2026-08-06

## Context

The product must be a desktop application and should be valuable to inspect as a Rust learning project. The interaction model requires fast text input, tooltips, custom formula painting, hit testing, local persistence, and cross-platform packaging.

## Decision

Use `eframe` and `egui` for the desktop application.

All primary UI and application logic shall be Rust. Do not use Electron, Tauri, an embedded browser, JavaScript, or a remote web application.

## Reasons

- Native Rust code is directly inspectable.
- `egui::Painter` supports custom formula rendering and hit overlays.
- Immediate-mode UI fits a small stateful tutor.
- `eframe` supplies the native window and platform integration.
- The architecture remains cross-platform without splitting logic across Rust and JavaScript.

## Consequences

- Some native widget behavior must be implemented manually.
- The project must build its own formula interaction layer.
- UI state must be managed carefully because immediate-mode rendering redraws each frame.
- Dependency upgrades may include breaking changes; versions must be pinned and upgraded deliberately.

## Rejected alternatives

### Tauri

Rejected because it would split the application across a Rust backend and web frontend or require a Rust-to-Wasm frontend plus browser rendering. That weakens the codebase as a direct Rust learning artifact.

### Electron

Rejected because it is not a Rust-native architecture and has a larger runtime footprint.

### GTK bindings

Rejected for v1 because the application needs unusually custom formula painting and cross-platform consistency. GTK remains a possible future platform-specific alternative.

### Bevy

Rejected because a full game engine is unnecessary for a typing tutor and would add architectural surface unrelated to the learning goals.

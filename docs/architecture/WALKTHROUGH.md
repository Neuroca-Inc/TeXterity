# Architecture walkthrough

TeXterity is arranged around one conserved identity chain:

```text
canonical source span
  -> tutor syntax node ID
  -> RaTeX layout box and display items
  -> native egui paint and hit region
  -> exact hint, guide, grading diagnostic, and persisted evidence
```

The source span is authoritative. Renderer output never recreates hint text, and
pixels never decide syntax ownership.

## Crate boundaries

`tutor_core` contains the deterministic application reducer, modes, session lifecycle,
mastery evidence, review scheduling, scoring, selection, and achievements. It has no UI,
database, or renderer dependency.

`tutor_latex` scans original UTF-8 byte spans, expands only bounded built-in macro
profiles, builds stable tutor syntax nodes, normalizes learner input, compares
structures, and produces localized diagnostics. It never imports RaTeX.

`tutor_renderer_ratex` is the sole upstream-renderer boundary. It invokes the pinned
RaTeX parser and layout engine, produces the flat display list, installs bundled math
fonts, and paints vector outlines through `egui`. RaTeX 0.1.14 does not retain tutor
IDs in its layout boxes, so the adapter performs a second, opaque-color-tagged layout.
The tag encodes tutor ownership; a mandatory geometry-parity assertion proves the
tagged and visible layouts are identical before ownership is accepted. Visible paint
always uses the untagged display list. No pixel sampling or geometric guess assigns a
node after layout.

`tutor_content` loads lesson assets into immutable indexes. Validation resolves skills,
prerequisite graphs, commands, capabilities, formulas, pools, and challenges before
anything reaches a session.

`tutor_storage` translates domain persistence DTOs to transactional SQLite rows. The
database schema cannot leak into the reducer. JSON export/import is separately
versioned and atomic.

`tutor_app` owns native widgets and executes reducer effects. A submission becomes an
`AppAction`; the reducer decides the domain transition; storage writes are explicit
effects; the next frame renders the resulting model.

## One answer, end to end

1. The session widget edits a plain Rust `String` and dispatches `SubmitAnswer`.
2. `tutor_latex` bounds and scans it, reports the earliest reliable syntax issue, or
   compares its normalized tree with the canonical tree and accepted alternatives.
3. `tutor_core` records correctness, strongest hint, response time, score, mastery, and
   review-stage changes in a deterministic state transition.
4. The reducer emits an attempt-persistence effect. `tutor_app` passes the domain DTO to
   `tutor_storage`, which commits the attempt and progress changes in one transaction.
5. The next native frame shows stable feedback without moving the answer field.

This route is unit-testable without opening a window; rendering and storage have
separate contract tests, and integration tests compose the full route.

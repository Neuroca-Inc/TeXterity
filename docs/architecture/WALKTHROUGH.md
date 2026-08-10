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

The standard paint API preserves every RaTeX color. A separate presentation-only
paint entry point lets `tutor_app` replace exact default-black visible ink with the
active theme's formula foreground. It does not alter metrics, item order, geometry,
tutor ownership, hit regions, source spans, or authored non-default colors. Corpus
and SVG callers continue to use the color-preserving path.

`tutor_content` loads lesson assets into immutable indexes. Validation resolves skills,
prerequisite graphs, commands, capabilities, formulas, pools, and challenges before
anything reaches a session.

Every exercise also declares an observability contract, independently of grading
strictness:

- `VisualReconstruction` asks for any accepted source that reproduces the visible
  mathematical structure.
- `SyntaxObjective` names source syntax that pixels cannot determine and attaches
  one or more source requirements to exact canonical tutor nodes.
- `ExactSource` is an explicit transcription drill; the workbench shows the
  canonical source and exact spelling is intentional.

Skills declare whether their evidence is visible structure or a source objective.
Catalog validation rejects any visual-only prompt that credits a source-objective
skill, any unresolved/mis-typed objective selector, any source requirement that the
canonical answer does not itself satisfy, and any exact-source exercise exposed in
Challenge or Endless. Challenges and pools are also checked against each exercise's
mode eligibility.

`tutor_storage` translates domain persistence DTOs to transactional SQLite rows. The
database schema cannot leak into the reducer. JSON export/import is separately
versioned and atomic.

`tutor_app` owns native widgets, route-local presentation state, bundled IBM Plex and
Lucide assets, deterministic logo rasterization, and reducer-effect execution. A
submission becomes an `AppAction`; the reducer decides the domain transition;
storage writes are explicit effects; the next frame renders the resulting model.

## Frontend and domain boundary

The v1.1 interface compresses navigation, not domain behavior. Curriculum rows may
start an existing Tutorial or Learning plan without requiring the intermediate
overview route. The Tutorial screen may present Explain and Demonstrate together,
but **Try it** advances the existing ordered stages before exposing the required
fragment gate. Hint, Fill Answer, pause, submit, advance, leave, and session-start
controls still call the established `TutorRuntime` actions.

Consequently, the frontend may own rail collapse, narrow-screen overlays, expanded
lesson details, selected Progress section, Hint/options drawers, settings drafts,
route scroll identity, and one-shot focus keys. It may not change prerequisites,
mastery, selection, plan length, timing, scoring, hint accounting, tutorial stage
order, parser/grader semantics, persistence DTOs, or content indexes.

`AppSettings` remains one JSON value under `app_settings_v1`. Serde defaults add the
frontend-only rail preference without a SQLite migration. Startup sanitation
normalizes safe shortcuts, migrates the legacy default pair, and writes a repaired
value back under the same key. Valid unrelated custom chords are retained.

## One answer, end to end

1. The three-row session editor edits a bounded Rust `String`. Plain `Enter` inserts
   a newline; a focus-scoped, consumed check shortcut dispatches `SubmitAnswer`.
2. `tutor_latex` bounds and scans it, reports the earliest reliable syntax issue, or
   compares its normalized tree with the canonical tree and accepted alternatives.
   Nonessential spacing and reviewed command aliases remain equivalent in Learning.
   After a structural match, source-objective requirements verify the selected
   construct at the corresponding tree position in the learner's original source;
   moving a required command or group elsewhere does not satisfy the objective.
3. `tutor_core` records correctness, strongest hint, response time, score, mastery, and
   review-stage changes in a deterministic state transition.
4. The reducer emits an attempt-persistence effect. `tutor_app` passes the domain DTO to
   `tutor_storage`, which commits the attempt and progress changes in one transaction.
5. The next native frame shows stable feedback without moving the answer field.

This route is unit-testable without opening a window; rendering and storage have
separate contract tests, and integration tests compose the full route.

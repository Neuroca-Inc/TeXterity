# TeXterity design QA

## Comparison target

- Source visual truth: `/home/justin/.codex/generated_images/019fda78-1b4e-7540-913a-2d3fb2581f9d/exec-07a04997-f3d9-46af-9501-5cb1a9bb9eaf.png`
- Implementation capture: `crates/tutor_app/tests/snapshots/session_dark_1536x1024.png`
- Full-view comparison: `docs/assets/design-qa-session-comparison.png`
- Focused workbench comparison: `docs/assets/design-qa-workbench-focused.png`
- Viewport: 1536 x 1024 native egui points
- Pixel dimensions: source 1536 x 1024; implementation 1536 x 1024
- Density normalization: both artifacts are 1x and were compared without resampling
- State: dark theme, expanded lesson rail, Group with Braces production workbench, first exercise, no answer entered

The mock is the approved hierarchy and visual-system reference rather than a literal content specification. The implementation intentionally does not paint hidden TeX grouping braces as mathematical ink. It presents the real expression, adds a clearly labeled amber teaching overlay, and states the source objective explicitly. The real catalog also contains 21 exercises rather than the mock's illustrative eight.

## Findings

No actionable P0, P1, or P2 differences remain.

- Fonts and typography: bundled IBM Plex Sans and IBM Plex Mono establish the same restrained sans/monospace hierarchy. Heading, body, secondary, and editor text remain readable at the reviewed sizes, with no clipping or accidental fallback visible.
- Spacing and layout: the 232-point rail, formula-first workbench, fixed inspector, feedback region, three-line editor, and primary action preserve the approved hierarchy. The 1024 x 700 layouts keep the inspector, editor, and action visible together; the 200% layout scrolls without overlap.
- Colors and tokens: the implementation follows the approved ink/slate balance. Teal is limited to focus, progress, selection, and the primary action; amber is limited to hints, cautions, and the explicitly non-mathematical objective overlay. Routine borders remain neutral.
- Image and icon fidelity: the official TeXterity SVG is rasterized with its superscript intact. Navigation uses the pinned Lucide icon family. No emoji, placeholder art, CSS drawings, or approximate logo assets are present.
- Copy and content: the implementation replaces the mock's semantically misleading visible braces with direct objective copy and a fixed formula inspector. The editor instructions state the multiline keyboard contract.
- States and accessibility: dark, light, both high-contrast variants, 100%, 200%, expanded rail, collapsed rail, formula focus, hover inspection, editor focus, feedback, and persisted rail preference were exercised. Formula ink and text contrast tests pass, and icon-only controls have accessible names.

## Interaction evidence

The real egui surface was driven through lesson selection, tutorial brief, fragment, production formula hover, editor focus, typed submission, visible feedback, mastery persistence, and advance. Separate acceptance flows cover source-objective rejection, exact-source rejection and acceptance, benign structural equivalence, representative spacing/environment/advanced notation, and rail persistence. This is a native desktop application, so browser-console inspection is not applicable; the exercised runtime surfaced no application error.

## Comparison history

1. First implementation comparison found a P2 undersized formula and excess formula-region dead space at 1536 x 1024. Adaptive formula sizing was added, bounded by available width and renderer metrics. Post-fix evidence is the accepted 1536 x 1024 implementation capture and both comparison images above.
2. The compact 1024 x 700 comparison found a P1 hidden formula inspector below the prompt scroll fold. The workbench now reserves a fixed inspector region at compact desktop heights. Post-fix evidence is `crates/tutor_app/tests/snapshots/session_dark_1024x700.png` and its light/high-contrast peers.
3. Increasing large-screen formula emphasis exposed a P1 compact-height clip during the next comparison. Compact windows now retain the reviewed 120-point cap while taller workbenches can scale short formulas to 184 points. The final 1024 x 700 capture is unclipped, and the 1536 x 1024 formula has the intended prominence.

## Primary interactions tested

- Choose and start an authored lesson directly.
- Advance the combined tutorial brief without skipping runtime gates.
- Complete the fragment and production stages.
- Focus and navigate formula regions; inspect original source fragments.
- Enter multiline LaTeX, check, receive feedback, persist mastery, and advance.
- Collapse, reopen, and persist the rail without narrow-window state corruption.
- Use the workbench at 1024 x 700, 1536 x 1024, four theme/contrast combinations, and 200% scaling.

## Follow-up polish

No P3 follow-up is required for this release.

final result: passed

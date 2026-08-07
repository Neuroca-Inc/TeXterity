# Native Rust LaTeX Typing Game
## Architecture and Engineering Specification

**Document status:** Build-ready specification, revision 1.1  
**Target release:** Desktop v1.0  
**Primary platform:** Linux desktop  
**Secondary platforms:** Windows and macOS  
**Implementation language:** Rust  
**Working package name:** `latex_typing_game`  
**Reference behavior:** LaTeX Typing Tutor, used only as interaction inspiration  
**Required math coverage:** Graduate-level mathematics, theoretical physics, experimental physics, and mathematical methods

---

## 1. Executive decision

The application shall be a **native desktop application written in Rust**. It shall not use Electron, Tauri, a browser shell, JavaScript, or an embedded web page for its primary interface. The recommended UI stack remains `eframe` plus `egui`, with application state, curriculum logic, grading, persistence, and interaction code implemented in Rust.

The production math renderer shall **not** be a small handwritten renderer. The application shall integrate the native Rust **RaTeX** crate family behind a tutor-owned adapter. RaTeX supplies a KaTeX-compatible lexer, parser, layout engine, display list, and native SVG/PNG/PDF output without JavaScript or a webview. The tutor shall add the capabilities RaTeX does not provide by itself: stable tutor node IDs, exact source spans, pedagogical grouping, hover hit regions, grading normalization, and curriculum metadata.

The application shall teach users to type LaTeX by presenting rendered mathematical or scientific structures and asking for the corresponding source. In Learning Mode, hovering over a rendered construct shall reveal the exact LaTeX fragment that produced that construct. A whole-expression guide shall also be available.

The required scope is not an introductory toy subset. The built-in curriculum and rendering capability shall target the notation routinely encountered in graduate mathematics and physics, including AMS-style mathematics, multiline environments, tensors and indices, bra-ket notation, operator notation, distributions, differential geometry, quantum mechanics, statistical mechanics, field theory, relativity, chemistry notation used in physics, scientific units, and proof trees. Arbitrary programmable TeX and every package on CTAN are not promised, but ordinary advanced mathematical and physical notation shall be a release requirement rather than a future aspiration.

The project shall be organized so a Rust learner can inspect it productively:

- domain logic shall be separated from UI code;
- third-party renderer integration shall be isolated behind a narrow adapter;
- source files shall remain small and focused;
- important algorithms shall have module-level documentation and executable tests;
- no hidden framework magic shall be required to understand session flow;
- first-party crates shall forbid unsafe Rust unless a future architecture decision explicitly approves a narrow exception.

## 2. Research basis and observed reference behavior

The public LaTeX Typing Tutor interface currently exposes four major modes: Tutorial, Learning, Challenge, and Endless. It advertises hover-to-reveal syntax in Learning Mode, a whole-question guide, timers and best times, achievements, level selection, challenge selection, dark mode, and local progress controls.[^ref-game]

The proposed desktop architecture uses `eframe`, the official framework for native applications built with `egui`. The framework supports native Linux, macOS, and Windows targets.[^eframe] `egui` is a pure-Rust immediate-mode GUI library and supports custom painting and hit testing.[^egui]

The required production math engine is the RaTeX crate family. RaTeX is a pure-Rust, KaTeX-compatible math renderer that exposes a parse tree, layout tree, and flat display list and can produce native PNG, SVG, and PDF output. Its published support includes fractions, radicals, integrals, matrices, aligned environments, stretchy delimiters, `mhchem` chemistry notation, physical-unit notation through `\pu`, equation numbering, and proof trees.[^ratex]

`katex-rs` is useful as a differential compatibility reference because it is a Rust reimplementation of KaTeX and emits HTML plus MathML. It is not the primary desktop renderer because `egui` does not natively paint HTML or MathML.[^katex-rs]

`pulldown-latex` provides a Rust pull parser and MathML renderer and may be used for parser comparison, MathML export, or accessibility tests. It is not sufficient by itself for native `egui` painting or tutor-specific source-to-region mapping.[^pulldown]

Tectonic is a complete embeddable TeX/LaTeX engine that compiles documents to PDF. It may be used behind an optional feature for full-document validation, corpus comparison, and later document-authoring lessons. It shall not be the per-keystroke renderer because it is substantially heavier, serializes engine execution, and does not directly provide the source-node hit regions required by hover teaching.[^tectonic]

The pedagogical design uses staged guidance, retrieval practice, immediate feedback, and transparent mastery gates. The goal is not merely to display syntax, but to move the learner from recognition to unassisted production.

## 3. Product goals

### 3.1 Primary goals

**G-001. Teach production, not recognition.**  
The learner must repeatedly type valid LaTeX rather than only select answers.

**G-002. Make syntax discoverable in place.**  
Hovering a visible construct shall reveal the exact source fragment responsible for it.

**G-003. Build durable skill.**  
Hints shall fade as mastery rises, and previously learned commands shall return in later mixed practice.

**G-004. Remain understandable as a Rust codebase.**  
The implementation shall be modular, deterministic, well tested, and suitable for learning Rust architecture.

**G-005. Work offline.**  
All core lessons, rendering, progress tracking, and achievements shall work without a network connection.

**G-006. Cover advanced mathematical and physical notation.**  
The release shall support the ordinary LaTeX math surface used across graduate mathematics and physics. The coverage baseline is the supported KaTeX/RaTeX math language plus the explicit advanced coverage matrix in this package. Unsupported programmable TeX or package-specific document behavior shall be identified precisely rather than being confused with ordinary advanced notation.

### 3.2 Secondary goals

- Support custom lesson and curriculum packs without recompiling the application.
- Support command, environment, and notation-family search and reference browsing.
- Support strict and permissive answer modes.
- Support safe, bounded macro aliases used by a lesson pack.
- Make progress exportable and inspectable.
- Provide deterministic exercise selection for reproducible tests.
- Provide an optional Tectonic-backed document validation path for later document-layout lessons.
- Keep rendering libraries replaceable through stable tutor-owned interfaces.

### 3.3 Non-goals for v1

- Claiming compatibility with every CTAN package or arbitrary TeX programming.
- Executing unrestricted macros, file I/O, shell escape, package installation, or network fetches from lesson content.
- Making full-page document compilation part of the latency-critical learning loop.
- Requiring a system TeX distribution.
- Cloud accounts, multiplayer, leaderboards, or online analytics.
- AI-generated grading.
- Semantic algebra equivalence such as proving two mathematically equal but structurally different expressions are the same.

---

## 4. Product scope

### 4.1 Required advanced math and physics coverage

The first complete release shall teach and render the following families. These are release requirements, not examples of possible future work.

1. **Core syntax and typography**: grouping, spacing, styles, text in math, math alphabets, font variants, phantom and overlap constructs, color where pedagogically relevant.
2. **Algebra and analysis**: fractions, roots, binomials, continued fractions, piecewise definitions, limits, sums, products, series, derivatives, partial derivatives, multiple and contour integrals, asymptotic notation, distributions, transforms, and special functions.
3. **Linear and multiline structures**: matrices, determinants, arrays, cases, aligned, align, alignat, gathered, split, equation, multiline derivations, tags, and suppressed numbering.
4. **Relations and extensible notation**: scalable delimiters, extensible arrows, annotations above and below relations, underbrace, overbrace, cancelation, accents, stacked symbols, and operator limits.
5. **Abstract mathematics**: set theory, logic, category-theory arrows, commutative-diagram notation that can be expressed in supported math syntax, algebraic structures, number theory, topology, differential forms, exact sequences, and proof trees.
6. **Geometry and tensors**: vectors, covectors, indices, tensor components, contractions, Christoffel symbols, curvature notation, differential geometry, manifolds, Lie derivatives, wedge products, Hodge stars, and coordinate-free operator notation.
7. **Quantum and field notation**: bra-ket notation, inner and outer products, commutators, anticommutators, expectation values, operators, hats, density matrices, time ordering, functional derivatives, path integrals, Lagrangians, Hamiltonians, propagators, Feynman slash notation when expressible through supported commands, and indexed fields.
8. **Classical and continuum physics**: mechanics, electromagnetism, thermodynamics, statistical mechanics, fluid mechanics, elasticity, waves, optics, relativity, astrophysics, plasma physics, and magnetohydrodynamics notation.
9. **Scientific notation adjuncts**: `mhchem` chemistry expressions through `\ce`, unit/value notation through `\pu`, SI-style units through curriculum aliases, and common constants and dimensions.
10. **Advanced challenge composition**: long mixed expressions and multiline derivations resembling the notation density of textbooks, research papers, and technical notes.

The full command-by-command target is maintained in `docs/ADVANCED_COVERAGE_MATRIX.md`. A built-in exercise may not use a command or environment absent from the tested capability registry.

### 4.2 Coverage contract and limits

“Advanced coverage” means that a learner can practice the mathematical notation normally typed in graduate mathematics and physics without repeatedly encountering artificial renderer gaps. It does not mean that the application executes arbitrary TeX programs.

The release shall provide:

- a generated renderer capability registry;
- a required corpus of representative formulas for every notation family;
- explicit statuses: `native`, `macro-expanded`, `tectonic-validation-only`, or `unsupported`;
- startup/build-time validation that all built-in exercises are `native` or `macro-expanded`;
- no silent degradation to plain text for unsupported commands;
- a documented process for promoting a missing construct into the native profile.

Safe macro expansion may be used for common package conveniences such as derivative, bra-ket, vector, tensor, or unit commands when they expand deterministically into supported primitive math commands. Macro expansion shall be bounded by depth, output length, and command whitelist.

### 4.3 Document LaTeX track

The content system shall also support a later document-authoring track covering document classes, sections, emphasis, lists, theorem environments, labels, references, tables, figures, bibliographies, and reusable commands. That track may use the optional Tectonic backend for compiled previews and validation. It shall not require replacing the core curriculum, grading, or persistence architecture.

### 4.4 Minimum content quantities for v1

- At least 36 lessons organized into foundation, intermediate, advanced mathematics, and advanced physics tracks.
- At least 750 authored exercises.
- At least 250 command, environment, or notation-family reference entries.
- At least 20 curated timed challenges.
- At least 6 mixed endless-mode pools: foundation, calculus, algebra/geometry, quantum, relativity/fields, and general advanced.
- At least 100 negative-control exercises used only in tests to verify grading rejects invalid or misleading alternatives.
- At least 500 formulas in the renderer conformance corpus, separate from ordinary curriculum exercises.

## 5. User modes

### 5.1 Tutorial Mode

Purpose: first exposure and guided construction.

Required behavior:

- Introduce one construct at a time.
- Show the rendered construct, its canonical syntax, argument structure, and a short explanation.
- Demonstrate one complete example before requiring an answer.
- Allow hover hints without penalty.
- Allow stepwise completion exercises, such as filling only a missing exponent.
- Do not use timers or score pressure.
- Record completion and errors, but do not reduce visible progress for mistakes.

### 5.2 Learning Mode

Purpose: active recall with available scaffolding.

Required behavior:

- Present a rendered expression and a single-line LaTeX input.
- Hovering any pedagogical region shall show the corresponding canonical LaTeX fragment.
- A `Show Guide` action shall reveal the canonical source for the whole expression.
- The learner may submit repeatedly until correct.
- Incorrect submissions shall produce a precise, nonjudgmental diagnostic.
- Hint use shall be recorded for mastery calculations.
- Time may be displayed, but shall not affect pass/fail.

### 5.3 Challenge Mode

Purpose: unassisted fluency under optional time pressure.

Required behavior:

- Hover hints disabled by default.
- Whole-expression guide hidden by default.
- Curated fixed exercise sequence.
- Timer, elapsed time, accuracy, and best clean time.
- Using a hint shall mark the run as assisted and exclude it from clean best-time records.
- A challenge shall be restartable without corrupting previous records.
- Challenge results shall show missed skills and recommended lessons.

### 5.4 Endless Mode

Purpose: adaptive mixed practice.

Required behavior:

- Continue until the user stops or makes a configurable number of errors.
- Select exercises using deterministic weighted sampling from unlocked skills.
- Track current streak and longest clean streak.
- Avoid immediate repeats.
- Increase difficulty only when prerequisite skills are stable.
- Allow a practice variant with hints and a clean variant without hints.

### 5.5 Focus Practice

Purpose: repair weak skills.

Required behavior:

- Generate a short session from the learner’s lowest mastery or most overdue skills.
- Explain why each skill was selected.
- Keep the session between 5 and 15 exercises by default.
- End with a before/after skill summary.

---

## 6. Core interaction contract

### 6.1 Session screen

The session screen shall contain:

- lesson or mode title;
- progress indicator;
- centered rendered prompt;
- single-line LaTeX input;
- submit action;
- optional guide action;
- feedback region;
- timer and score when applicable;
- pause/back control;
- theme and text-scale access through settings.

### 6.2 Keyboard behavior

- `Enter`: submit.
- `Ctrl+Enter`: submit and advance immediately when correct.
- `Escape`: pause or return confirmation.
- `Ctrl+H`: show or hide whole-expression guide when allowed.
- `Tab`: move focus between input and controls.
- `Alt+Left` / `Alt+Right`: navigate previous or next hoverable formula region for keyboard-only use.
- `F1`: open the command reference for the currently focused construct.

All shortcuts shall be configurable where practical and shall never prevent ordinary typing of LaTeX characters.

### 6.3 Hover behavior

The renderer shall emit hit regions for each pedagogically meaningful syntax node.

Required selection rule:

1. Select the smallest visible node containing the pointer.
2. If multiple nodes have equal area, select the deepest syntax-tree node.
3. Holding `Shift` selects the nearest enclosing construct.
4. The tooltip appears after a configurable delay, default 150 ms.
5. Moving between adjacent regions shall update the tooltip without flicker.

Examples for the expression:

```latex
\sum_{n=1}^{\infty} \frac{1}{n^{2}}
```

- Hover the sum glyph: `\sum`
- Hover the lower limit: `_{n=1}`
- Hover the upper limit: `^{\infty}`
- Hover the fraction bar or fraction container: `\frac{1}{n^{2}}`
- Hover the exponent 2: `^{2}`
- Hold `Shift` over the denominator: `n^{2}`

The tooltip shall contain:

- exact canonical source fragment;
- construct name;
- one-sentence explanation;
- argument signature when relevant;
- optional keyboard note.

### 6.4 Whole-expression guide

The guide shall show:

- the full canonical source;
- syntax highlighting by token category;
- optional segmented view aligned to formula regions;
- a copy action;
- no automatic insertion into the answer field unless the user explicitly chooses `Fill Answer` in Tutorial Mode.

---

## 7. Pedagogical model

### 7.1 Instruction sequence

Every new construct shall follow this sequence:

1. **Explain:** name, purpose, and argument structure.
2. **Demonstrate:** one complete worked example.
3. **Complete:** learner fills a missing fragment.
4. **Produce with hover:** learner types the whole expression with local hints available.
5. **Produce without hover:** learner types a near-transfer expression.
6. **Mix:** the construct appears with previously learned syntax.
7. **Review later:** the construct returns after delay and in a different expression family.

### 7.2 Hint levels

The system shall record the strongest hint used per attempt:

- `None`
- `RegionNameOnly`
- `RegionSyntax`
- `WholeGuide`
- `FilledAnswer`

Only `None` and `RegionNameOnly` count as independent production for mastery gates.

### 7.3 Feedback sequence

On an incorrect answer, the app shall diagnose in this order:

1. empty input;
2. lexical error, such as an unfinished command;
3. delimiter or brace mismatch;
4. unsupported command;
5. wrong command or symbol;
6. missing argument;
7. wrong nesting or script attachment;
8. structurally valid but not one of the accepted answers.

Feedback shall identify the earliest reliable mismatch and show a short repair cue. It shall not dump an internal parser error.

### 7.4 Mastery model

The mastery model shall be transparent and deterministic. No machine-learning model is required.

Each skill stores:

- attempts;
- independent correct attempts;
- assisted correct attempts;
- incorrect attempts;
- current mastery score in `[0, 1]`;
- last practiced timestamp;
- next review timestamp;
- current review stage.

Per-attempt evidence:

```text
correctness   = 1.0 if correct else 0.0
independence  = 1.0 no hint
                0.85 region name only
                0.65 region syntax
                0.35 whole guide
                0.10 filled answer
fluency       = clamp(target_time_ms / response_time_ms, 0.60, 1.00)
evidence      = correctness * independence * fluency
```

Update rule:

```text
alpha = 0.30 for incorrect attempts
alpha = 0.20 for correct attempts
mastery_next = mastery + alpha * (evidence - mastery)
```

A skill is considered stable when all are true:

- at least 8 total attempts;
- at least 4 independent correct attempts;
- mastery score at least `0.80`;
- at least 2 of the last 3 attempts were independently correct.

These constants shall live in a versioned configuration object and be covered by tests.

### 7.5 Review scheduling

Default review stages:

| Stage | Delay |
|---|---:|
| 0 | same session |
| 1 | 10 minutes |
| 2 | 1 day |
| 3 | 3 days |
| 4 | 7 days |
| 5 | 21 days |
| 6 | 60 days |

A clean correct attempt advances one stage. An assisted correct attempt keeps the stage. An incorrect attempt drops one stage, never below zero.

---

## 8. Curriculum architecture

### 8.1 Skill graph

Skills form a directed acyclic prerequisite graph.

Example:

```text
syntax.braces
├── math.superscript
├── math.subscript
├── math.fraction
└── math.root

math.superscript + math.subscript
├── math.sum_limits
├── math.integral_bounds
└── math.tensor_indices
```

The content validator shall reject cycles, missing prerequisites, duplicate IDs, and exercises that reference unknown skills.

### 8.2 Lesson definition

Each lesson shall define:

- stable ID;
- title and short description;
- prerequisite skill IDs;
- skills introduced;
- ordered tutorial steps;
- exercise pools;
- mastery gate;
- optional challenge mapping;
- version.

### 8.3 Exercise definition

Each exercise shall define:

- stable ID;
- canonical LaTeX source;
- accepted alternatives;
- target skills;
- difficulty from 1 to 10;
- estimated response time;
- explanation;
- optional node-hint overrides;
- allowed modes;
- tags such as calculus, physics, matrices;
- content version.

The canonical LaTeX source is parsed at load time into the same syntax tree used for rendering and hover regions. This prevents the displayed expression, guide, and grading target from drifting apart.

### 8.4 Command registry

Every supported command or construct shall have a registry entry:

```rust
pub struct CommandSpec {
    pub canonical: CommandName,
    pub aliases: Vec<CommandName>,
    pub display_name: String,
    pub category: CommandCategory,
    pub signature: Vec<ArgumentSpec>,
    pub explanation: String,
    pub examples: Vec<String>,
    pub skill_ids: Vec<SkillId>,
    pub support_level: SupportLevel,
}
```

The registry is the source of truth for:

- parser arity;
- tooltip names;
- reference pages;
- syntax highlighting;
- unsupported-command diagnostics;
- lesson authoring validation.

### 8.5 Content versioning

- Content IDs are immutable once released.
- Text and metadata may change without changing IDs.
- Semantic changes to an exercise require a new ID or major content version.
- Progress shall reference stable IDs and remain valid across content updates.
- Removed exercises remain in migration metadata so historical attempts are readable.

---

## 9. System architecture

### 9.1 Architectural style

Use a small Rust workspace with a pure domain core, a tutor-owned LaTeX model, a dedicated RaTeX adapter, and a native UI shell.

```text
┌──────────────────────────────────┐
│        tutor_app (eframe)        │
│ screens, widgets, input, paint   │
└────────────────┬─────────────────┘
                 │ actions / views
┌────────────────▼─────────────────┐
│            tutor_core            │
│ sessions, mastery, selection     │
└──────────┬───────────────┬───────┘
           │               │
┌──────────▼─────────┐  ┌──▼────────────────┐
│    tutor_latex     │  │   tutor_content   │
│ spans, AST, grade  │  │ lessons, registry │
└──────────┬─────────┘  └──┬────────────────┘
           │                │
┌──────────▼────────────────▼───────┐
│       tutor_renderer_ratex        │
│ parse, layout, DisplayList, hits  │
└────────────────┬──────────────────┘
                 │
        ┌────────▼─────────┐
        │  tutor_storage   │
        │ SQLite + export  │
        └──────────────────┘
```

Storage is not a dependency of the renderer in code. The diagram only shows that the application composes all subsystems.

### 9.2 Required workspace crates

#### `tutor_core`

Pure domain logic. No GUI or renderer dependency.

Responsibilities:

- app route and session state machines;
- exercise selection;
- scoring;
- mastery and review scheduling;
- achievements;
- action reduction;
- domain errors;
- deterministic randomization interfaces.

#### `tutor_latex`

Tutor-owned source, syntax, normalization, and grading model.

Responsibilities:

- original-source scanning and exact spans;
- bounded macro profiles and expansion provenance;
- tutor syntax tree and stable node IDs;
- normalization and structural equivalence;
- diagnostics;
- pedagogical grouping and hover metadata;
- renderer-independent capability types.

#### `tutor_renderer_ratex`

All production integration with the RaTeX crate family.

Responsibilities:

- invoke RaTeX parsing and layout;
- adapt RaTeX parse nodes and layout boxes;
- propagate tutor node IDs;
- convert DisplayList primitives to `egui` painting;
- produce SVG and raster test output;
- derive hit-region geometry;
- load bundled fonts and manage render caches;
- generate and verify the renderer capability manifest.

No other first-party crate may directly depend on RaTeX APIs.

#### `tutor_content`

Content loading and validation.

Responsibilities:

- load built-in TOML content;
- validate command and capability registries;
- validate lesson and prerequisite graphs;
- parse every canonical expression at build time or startup;
- reject built-in content that is not native or approved macro-expanded syntax;
- build immutable runtime indexes;
- expose content queries.

#### `tutor_storage`

Local persistence.

Responsibilities:

- SQLite schema and migrations;
- progress repository;
- attempt log;
- settings;
- import/export;
- recovery and backup.

#### `tutor_app`

Native desktop shell.

Responsibilities:

- `eframe::App` implementation;
- screens and widgets;
- theme and accessibility settings;
- input collection;
- dispatch domain actions;
- paint formula output supplied by the renderer adapter;
- file dialogs for import/export;
- error presentation.

#### `tutor_document_tectonic` optional

Feature-gated full-document validation and preview.

Responsibilities:

- compile controlled document fixtures through Tectonic;
- load only a pinned local bundle;
- enforce document-track sandbox rules;
- return PDF bytes and diagnostics;
- remain absent from default builds until document lessons are enabled.

#### `xtask`

Developer utilities.

Responsibilities:

- validate all content;
- generate content and capability indexes;
- render golden formula fixtures;
- run renderer corpus and differential tests;
- package release assets;
- run the full quality gate.

### 9.3 Dependency direction

Allowed:

```text
tutor_app -> tutor_core, tutor_latex, tutor_renderer_ratex, tutor_content, tutor_storage
tutor_content -> tutor_latex, tutor_renderer_ratex capability API, tutor_core domain IDs
tutor_renderer_ratex -> tutor_latex renderer DTOs
tutor_storage -> tutor_core persistence DTOs
tutor_document_tectonic -> tutor_latex document DTOs
tutor_latex -> no GUI, storage, or third-party renderer crate
tutor_core -> no app, storage, renderer, or GUI crate
```

Forbidden:

- UI types in the domain core.
- Direct RaTeX imports outside `tutor_renderer_ratex`.
- Tectonic imports outside `tutor_document_tectonic`.
- Database rows leaking into domain logic.
- Content loaders mutating session state.
- Renderer code reading the database.
- Cyclic crate dependencies.

### 9.4 State update pattern

Use an explicit action reducer:

```rust
pub fn reduce(
    model: &mut AppModel,
    action: AppAction,
    services: &mut Services,
) -> Vec<AppEffect>;
```

Examples of `AppAction`:

- `StartLesson(LessonId)`
- `AnswerChanged(String)`
- `SubmitAnswer`
- `RevealRegion(NodeId)`
- `RevealWholeGuide`
- `AdvanceExercise`
- `PauseSession`
- `ResumeSession`
- `FinishSession`

Effects include persistence writes, sound playback, or asynchronous formula cache work. Pure state transitions shall remain unit-testable without launching a window.

---

## 10. LaTeX language subsystem

### 10.1 Broad math language, bounded execution

The application shall support a broad LaTeX math language while keeping execution bounded and deterministic. The baseline syntax is the RaTeX/KaTeX-compatible math surface plus the explicit advanced coverage matrix. “Bounded” applies to execution and package behavior, not to an intentionally tiny curriculum.

The production pipeline is:

```text
canonical source
    -> tutor source scanner and span table
    -> bounded macro expansion
    -> RaTeX lexer/parser
    -> tutor AST adapter with stable NodeId + SourceSpan
    -> RaTeX layout tree and DisplayList
    -> egui painting + tutor hit regions
```

The command capability registry determines:

- whether a command is native, macro-expanded, validation-only, or unsupported;
- argument signature and optional arguments;
- pedagogical name and explanation;
- normalization rules;
- skill and curriculum ownership;
- renderer and grader test fixtures.

### 10.2 Source scanner and lexer requirements

The tutor source scanner shall:

- preserve UTF-8 byte ranges for every token and macro expansion boundary;
- distinguish control words from control symbols;
- track braces, delimiters, alignment separators, row separators, and environment boundaries;
- retain original source even after safe macro expansion;
- reject input longer than a configured maximum, default 16,384 bytes for ordinary exercises and a higher explicit limit for document-track fixtures;
- enforce bounded macro expansion depth and output size;
- never panic on arbitrary UTF-8 input;
- produce recoverable lexical diagnostics.

RaTeX may perform its own internal lexing. The tutor scanner remains required because exact original source spans and expansion provenance are product data, not renderer implementation details.

### 10.3 Parser and adapter requirements

The parser integration shall:

- use `ratex-parser` as the production math parser unless an ADR approves a replacement;
- adapt RaTeX parse nodes into a tutor-owned lossless syntax representation;
- assign stable node IDs within one parse;
- preserve original source spans through macro expansion;
- enforce maximum nesting depth, default 128;
- distinguish missing arguments from unknown commands;
- attach scripts, limits, accents, and environment cells to the correct parent;
- preserve enough syntax to reconstruct the exact canonical fragment for hover hints;
- expose parser errors without leaking internal traces;
- tolerate upstream API changes through a single adapter crate rather than throughout the application.

If upstream RaTeX does not expose enough source-position or layout metadata, the project shall maintain a narrowly scoped pinned patch or fork. The patch may add source spans and tutor node IDs, but shall not duplicate the renderer.

### 10.4 Tutor syntax tree

The tutor-owned tree shall cover at least:

```rust
pub enum MathNodeKind {
    Row(Vec<NodeId>),
    Symbol(Symbol),
    Command(CommandCall),
    Group(NodeId),
    Fraction { numerator: NodeId, denominator: NodeId },
    Binomial { upper: NodeId, lower: NodeId },
    Radical { index: Option<NodeId>, radicand: NodeId },
    Scripts { base: NodeId, sub: Option<NodeId>, sup: Option<NodeId> },
    Operator { symbol: OperatorSymbol, limits: Limits },
    UnderOver { base: NodeId, under: Option<NodeId>, over: Option<NodeId> },
    Delimited { left: Delimiter, body: NodeId, right: Delimiter },
    Accent { kind: AccentKind, body: NodeId },
    Array { environment: EnvironmentKind, rows: Vec<Vec<NodeId>>, alignment: Vec<ColumnAlignment> },
    EquationGroup { environment: EnvironmentKind, rows: Vec<EquationRow> },
    Chemistry(NodeId),
    ProofTree(ProofTreeNode),
    Style { style: MathStyleChange, body: NodeId },
    Text(String),
}
```

Every node includes:

- `NodeId`;
- original `SourceSpan`;
- optional expanded-source span;
- macro-expansion provenance;
- parent ID and child IDs;
- associated skill IDs;
- command registry link;
- pedagogical grouping policy;
- layout-region IDs produced by the renderer adapter.

### 10.5 Safe macro profiles

The built-in application may define deterministic macro profiles for common notation families. Profiles shall be versioned content assets, not arbitrary executable preambles.

Required safeguards:

- recursion forbidden or bounded to a small declared depth;
- total expanded bytes bounded;
- no file access, shell escape, networking, package loading, counters, assignments, or global mutation;
- every macro has a declared argument signature;
- expanded form must validate against the native capability registry;
- hover may show the typed macro, the primitive expansion, or both according to lesson intent.

### 10.6 Normalization and grading

Grading shall happen in layers.

#### Layer 1: lexical cleanup

Allowed normalizations:

- leading and trailing whitespace;
- insignificant whitespace outside text-bearing commands;
- optional outer math delimiters such as `$...$`, `\(...\)`, or `\[...\]` when lesson policy allows;
- line endings.

#### Layer 2: syntax normalization

Allowed by default:

- braces around a single script atom: `x^2` equals `x^{2}`;
- braces around a single command argument when grammar permits;
- canonical command aliases explicitly declared equivalent in the command registry;
- spacing differences only when the exercise marks spacing as nonessential;
- approved macro aliases when the exercise teaches the resulting notation rather than the literal macro spelling.

#### Layer 3: structural comparison

Parse the learner answer and compare its normalized syntax tree with:

1. the canonical answer;
2. each content-authored accepted alternative.

The grader shall not silently treat visually similar but semantically different commands as equivalent. For example, `\times` and `\cdot` are not interchangeable unless the exercise explicitly allows both.

### 10.7 Strictness modes

- **Learning strictness:** accepts safe structural equivalents and approved notation aliases.
- **Canonical strictness:** requires the lesson’s canonical command choices but still ignores insignificant grouping.
- **Exact-source strictness:** exact normalized source match; used for package-command and formatting drills.

The selected strictness shall be visible to the learner.

### 10.8 Diagnostic model

```rust
pub struct AnswerDiagnostic {
    pub category: DiagnosticCategory,
    pub message: String,
    pub learner_span: Option<SourceSpan>,
    pub expected_node: Option<NodeId>,
    pub repair_hint: Option<String>,
    pub renderer_support: Option<CapabilityStatus>,
}
```

The first diagnostic shown shall be the smallest reliable correction, not a cascade of secondary errors.

## 11. Native math rendering subsystem

### 11.1 Required renderer stack

The production renderer shall use the **RaTeX** crate family behind a tutor-owned `MathRenderer` adapter.

Required dependencies or equivalent pinned package names:

- `ratex-parser`: LaTeX token stream to parse-node AST;
- `ratex-layout`: AST to TeX-style layout boxes and flat display list;
- `ratex-types`: renderer-neutral display-list types;
- `ratex-svg`: self-contained vector output for golden tests and export;
- `ratex-render`: optional raster output for tests, thumbnails, and fallback caching;
- `ratex-katex-fonts` or an audited bundled equivalent for offline fonts.

The application shall not reimplement fractions, radicals, delimiter growth, matrices, large operators, or advanced symbol placement from scratch unless a measured renderer defect requires a narrowly scoped fix.

### 11.2 Rendering contract

The tutor adapter accepts a tutor syntax tree and produces:

```rust
pub struct FormulaLayout {
    pub bounds: Rect,
    pub baseline: f32,
    pub display_list: RatexDisplayList,
    pub hit_regions: Vec<HitRegion>,
    pub capability_report: CapabilityReport,
}
```

A `HitRegion` contains:

- tutor syntax-tree node ID;
- one or more rectangles or paths;
- depth;
- pedagogical priority;
- exact original canonical source span;
- optional expanded-source span;
- tooltip metadata;
- one or more renderer display-item IDs.

### 11.3 Backend abstraction

```rust
pub trait MathRenderer {
    fn capabilities(&self) -> &CapabilityRegistry;
    fn layout(&mut self, tree: &MathTree, style: MathStyle) -> Result<FormulaLayout, RenderError>;
    fn paint(&mut self, painter: &egui::Painter, origin: egui::Pos2, layout: &FormulaLayout);
}
```

Required implementations:

1. `RatexEguiRenderer`
   - production backend;
   - converts RaTeX display-list primitives into `egui` shapes and textures;
   - preserves vector geometry where practical;
   - bundles required fonts and works offline;
   - emits node-linked geometry for hover hit testing.

2. `RatexSvgTestRenderer`
   - deterministic test and export backend;
   - uses self-contained SVG with embedded glyph outlines;
   - produces golden fixtures and diagnostic artifacts;
   - is not used as an HTML/webview surface.

A temporary `SimpleMathRenderer` may exist only for a very early spike. It shall not become the production architecture and shall be removed once the RaTeX adapter paints the first vertical slice.

### 11.4 Source-to-layout mapping

Hover teaching requires stronger metadata than ordinary rendering.

The integration shall carry a stable tutor `NodeId` through these stages:

```text
original source span
    -> tutor AST node
    -> RaTeX parse/layout node or adapter record
    -> one or more DisplayItems
    -> one or more HitRegions
```

Preferred implementation order:

1. Use any upstream source span and layout-box metadata exposed by RaTeX.
2. Add a tutor adapter that records layout boxes as each tutor node is lowered.
3. If necessary, maintain a minimal pinned RaTeX patch that attaches opaque tutor node IDs to parse nodes, layout boxes, and display items.
4. Do not infer semantic node ownership from final pixels.

A renderer update shall fail compatibility tests if any built-in formula loses complete node-to-region mapping.

### 11.5 Rendering coverage baseline

The native renderer shall pass the advanced coverage matrix, including:

- nested fractions, roots, scripts, and styles;
- large and multiple operators with limits;
- scalable and stacked delimiters;
- matrices, arrays, cases, aligned, align, gather, split, and tagged equations;
- accents, braces, cancellation, overset/underset, extensible arrows, and stacked relations;
- math alphabets and bold symbols;
- tensor/index-heavy expressions;
- bra-ket and quantum-operator notation through native commands or safe macros;
- `\ce` and `\pu` notation;
- proof trees;
- Unicode text fallback where permitted by lesson policy.

The application shall not call a feature “supported” merely because parsing succeeds. Support requires correct layout, paint, hit regions, guide extraction, grading, and diagnostics.

### 11.6 Full-document and compatibility backends

Optional backends shall remain outside the latency-critical math path:

- `TectonicDocumentBackend`: compile controlled document fixtures to PDF for document-track preview, package validation, and compatibility tests. It shall use a pinned local bundle and shall not download packages at runtime.
- `KatexRsOracle`: render or parse selected corpus entries to HTML/MathML for differential syntax tests. It shall not introduce a webview.
- `PulldownMathmlExporter`: produce MathML for accessibility experiments or export.

Failure of an optional backend shall not break ordinary native math lessons.

### 11.7 Font and glyph strategy

- Bundle the exact KaTeX-compatible fonts required by the selected RaTeX release, subject to license review.
- Do not rely on system font availability for core math symbols.
- Keep font and renderer versioning in the capability manifest.
- Provide deterministic Unicode fallback rules for text commands.
- Cache display lists, tessellated paths, and textures by canonical syntax, renderer version, font identity, scale, and theme-sensitive style.

### 11.8 Rendering performance targets

- Cached formula paint: under 1 ms on a modest laptop.
- New typical formula parse plus layout: under 8 ms.
- Complex multiline formula parse plus layout: under 30 ms p95.
- Hover hit test: under 0.2 ms for a formula with 500 regions.
- No visible input lag while typing.
- Cache memory bounded by configurable least-recently-used eviction.
- Tectonic work, when enabled, runs asynchronously and never blocks input or hover.

### 11.9 Rendering correctness and compatibility tests

- Golden SVG and raster images for every notation family.
- Differential corpus tests against upstream RaTeX examples and selected KaTeX references.
- Baseline alignment, nested script, large-operator, stretchy delimiter, matrix, multiline, chemistry, unit, and proof-tree fixtures.
- Hover-region overlays rendered in test mode.
- Every visible display item is either mapped to a tutor node or explicitly marked decorative.
- No `NaN`, infinite dimensions, negative widths, or panics for fuzzed supported syntax.
- Upstream renderer upgrades require a reviewed golden diff and a full capability-registry regeneration.

## 12. Exercise selection and session engine

### 12.1 Deterministic selection

The selector shall accept an injected random source. Tests shall use a fixed seed.

Candidate priority:

```text
priority = due_factor
         * weakness_factor
         * lesson_relevance
         * difficulty_fit
         * anti_repeat_factor
         * novelty_factor
```

Constraints:

- prerequisites must be unlocked;
- no exact exercise repeat within the previous 5 items unless the pool is exhausted;
- no skill shall dominate more than 40% of a mixed session;
- new material shall not exceed 30% of an adaptive session;
- failed exercises may reappear after at least 2 intervening exercises.

### 12.2 Attempt lifecycle

```text
PromptShown
  -> AnswerEditing
  -> Submitted
     -> Incorrect -> AnswerEditing
     -> Correct -> FeedbackShown -> Advance
  -> Paused
  -> Abandoned or Completed
```

Time measurement:

- response time starts when the prompt becomes stable and input is focused;
- pauses, window loss longer than 5 seconds, and guide-open time are excluded from clean fluency timing;
- timing uses a monotonic clock;
- wall-clock timestamps are used only for persistence and review scheduling.

### 12.3 Scoring

Learning and Tutorial Modes shall emphasize progress, not points.

Challenge and Endless scoring:

```text
base_correct      = 100
independence_mult = 1.00 no hint
                    0.70 region hint
                    0.25 whole guide
speed_mult        = clamp(target_time / response_time, 0.50, 1.50)
streak_mult       = min(1.00 + 0.02 * streak, 1.50)
score_delta       = round(base_correct * independence_mult * speed_mult * streak_mult)
```

Incorrect answers reset the clean streak but shall not subtract accumulated score by default.

---

## 13. Persistence architecture

### 13.1 Storage choice

Use SQLite through a synchronous Rust library such as `rusqlite`. The dataset is small, and a synchronous repository is simpler than introducing an async runtime.

### 13.2 Database tables

Minimum schema:

```text
schema_migrations
profiles
settings
lesson_progress
skill_progress
exercise_attempts
challenge_records
achievements
content_migrations
```

### 13.3 Attempt record

```rust
pub struct AttemptRecord {
    pub id: AttemptId,
    pub profile_id: ProfileId,
    pub exercise_id: ExerciseId,
    pub content_version: u32,
    pub mode: Mode,
    pub started_at: OffsetDateTime,
    pub response_ms: u64,
    pub correct: bool,
    pub hint_level: HintLevel,
    pub submissions: u32,
    pub diagnostic_category: Option<DiagnosticCategory>,
}
```

Raw learner answers shall be optional and disabled by default. The app does not need them for mastery.

### 13.4 Reliability requirements

- Run migrations transactionally.
- Commit each completed attempt in one transaction.
- Keep a rolling backup before schema migration.
- Recover gracefully from a locked or corrupt database.
- Never erase progress without an explicit confirmation naming the scope.
- Export progress to a documented JSON format.
- Import shall validate versions and never partially overwrite on failure.

### 13.5 Local-first privacy

- No telemetry by default.
- No account required.
- No network calls for normal use.
- Settings shall clearly state where progress is stored.
- Exported files shall contain no machine identifier.

---

## 14. UI architecture and screens

### 14.1 App routes

```rust
pub enum AppRoute {
    Home,
    ModeSelect,
    Curriculum,
    LessonOverview(LessonId),
    Session(SessionId),
    SessionResults(SessionId),
    Progress,
    CommandReference(Option<CommandId>),
    Achievements,
    Settings,
    About,
}
```

### 14.2 Required screens

#### Home

- Continue last lesson.
- Start Tutorial, Learning, Challenge, or Endless.
- Show due reviews.
- Show a compact progress summary.

#### Curriculum

- Lessons grouped into tracks.
- Locked lessons show explicit prerequisites.
- Stable, learning, and due-review states are visually distinct.
- No critical meaning communicated by color alone.

#### Session

- Minimal visual noise.
- Formula remains centered and large.
- Input stays visible without scrolling at common window sizes.
- Feedback does not move the input vertically after each submission.

#### Results

- correctness;
- hint use;
- response-time distribution;
- skills improved;
- skills still weak;
- next recommended action.

#### Progress

- skill mastery table;
- due-review list;
- lesson completion;
- challenge records;
- recent practice history;
- export and reset controls.

#### Command reference

- search by command, symbol, name, or category;
- canonical syntax;
- argument signature;
- rendered example;
- related commands;
- lessons using the command.

### 14.3 Responsive layout

Target minimum usable size: `1024 × 700` logical pixels.

The UI shall scale correctly at:

- 100%;
- 125%;
- 150%;
- 200%.

The formula viewport may scroll horizontally for very large expressions, but beginner lessons shall avoid requiring it.

### 14.4 Theme

- System, Light, and Dark modes.
- High-contrast option.
- Reduced-motion option.
- User-selectable UI scale and formula scale.
- Theme values centralized in a `ThemeTokens` structure.

---

## 15. Accessibility requirements

- Full keyboard operation for all core flows.
- Formula regions navigable without a mouse.
- Visible focus indication.
- Tooltips accessible as focus popovers.
- Scalable text and formulas.
- High-contrast mode.
- Correct/incorrect state conveyed by icon and text, not color alone.
- Optional sound feedback with independent volume and mute.
- Reduced animation.
- Screen-reader semantics through the GUI framework’s accessibility integration where available.
- Avoid timers as mandatory progression gates.

---

## 16. Security and robustness

### 16.1 Input safety

- No external process execution for grading or rendering.
- No shell invocation.
- No user macro expansion in v1.
- Input length, nesting depth, matrix dimensions, and environment counts are bounded.
- All parser entry points return typed errors.
- Fuzz tests must prove arbitrary UTF-8 does not panic.

### 16.2 Content safety

Custom lesson packs shall be treated as untrusted data.

- Parse with bounded sizes.
- Reject duplicate IDs.
- Reject unknown commands unless pack declares a compatible extension.
- Reject cyclic prerequisites.
- Reject paths outside the pack root.
- Do not execute scripts.
- Do not load remote assets.

### 16.3 Error handling

- `thiserror` for library error enums.
- `anyhow` allowed only at binary or tooling boundaries.
- No `unwrap()` or `expect()` in production paths unless an invariant is statically guaranteed and documented.
- User-facing errors state what failed, what was preserved, and the next action.

---

## 17. Rust code quality requirements

### 17.1 Language and lint policy

Workspace root:

```rust
#![forbid(unsafe_code)]
```

CI shall run:

```text
cargo fmt --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo doc --workspace --no-deps
```

### 17.2 Module size and cohesion

- Aim for source files under 400 lines.
- Files over 500 lines require a documented reason.
- One primary responsibility per module.
- Avoid generic `utils.rs`; name modules after the concept they implement.
- Public domain types require rustdoc.
- Complex algorithms require an example or invariant section in rustdoc.

### 17.3 Educational readability

- Prefer explicit types at subsystem boundaries.
- Prefer enums over stringly typed states.
- Prefer newtypes for IDs.
- Use iterators where they improve clarity, not to compress logic.
- Avoid macros for ordinary control flow.
- Avoid unnecessary async.
- Avoid global mutable state.
- Make ownership boundaries visible and intentional.
- Include tests next to the module for local behavior and integration tests for cross-crate flows.

### 17.4 Dependency policy

- Pin dependency versions through `Cargo.lock` for application builds.
- Pin the RaTeX crate family to one mutually compatible release set; do not mix versions casually.
- Isolate all RaTeX APIs in `tutor_renderer_ratex` so upstream changes do not leak into domain or UI crates.
- Maintain contract tests for parse nodes, layout dimensions, display items, capability status, and node mapping.
- Optional Tectonic support shall be feature-gated and packaged only with a pinned local support bundle.
- Add a dependency only when it removes more complexity than it introduces.
- Prefer maintained Rust-native libraries.
- Record major dependency decisions in ADR files.
- Run license and vulnerability checks in CI.

---

## 18. Testing strategy

### 18.1 Unit tests

Required coverage:

- lexer tokenization and spans;
- parser node attachment;
- brace and delimiter diagnostics;
- normalization idempotence;
- accepted-alternative grading;
- hover source-fragment extraction;
- mastery updates;
- review scheduling;
- challenge scoring;
- state reducer transitions;
- content validation;
- database migrations.

### 18.2 Property tests

Use property testing for:

- normalization is idempotent;
- parse of valid generated supported-language inputs never panics;
- arbitrary UTF-8 never panics;
- layout dimensions remain finite;
- hit regions remain within or intentionally overlap formula bounds;
- export/import round trip preserves progress;
- deterministic selector repeats exactly under the same seed and state.

### 18.3 Golden tests

- Formula render images.
- Syntax-highlighted guide output.
- Diagnostic messages for representative errors.
- Content index generation.
- UI screenshots for major screens and scaling factors.

Golden updates require explicit review.

### 18.4 Integration tests

Automate these flows:

1. Fresh profile completes first tutorial.
2. Learning Mode hover reveals exact fragments.
3. Incorrect answer produces a localized diagnostic.
4. Correct equivalent syntax is accepted.
5. Challenge hint use invalidates clean record.
6. Endless Mode avoids recent repeats.
7. Progress persists across restart.
8. Export, reset, and import restore the same progress.
9. Corrupt custom content fails without damaging built-in content.
10. Database migration preserves prior attempts.

### 18.5 Fuzzing

Fuzz targets:

- lexer;
- parser;
- normalizer;
- structural comparer;
- formula layout;
- custom content loader.

### 18.6 Benchmarks

Benchmark:

- parse common expressions;
- normalize and compare answers;
- layout formulas;
- hit-test regions;
- load full curriculum;
- adaptive selection over 10,000 simulated attempts.

---

## 19. Performance and resource budgets

On a modest laptop:

- Cold start to interactive home screen: under 1.5 seconds target, under 3 seconds hard limit.
- Typical memory usage: under 150 MB target.
- Steady UI frame time: under 16.7 ms at 60 Hz.
- Input-to-visible-character latency: under one frame.
- Curriculum load and validation: under 500 ms in release build.
- Progress database write: under 20 ms p95.
- Release package: target under 60 MB excluding optional content packs.

Performance tests shall run on a documented reference machine and report regressions.

---

## 20. Logging and diagnostics

- Use structured `tracing` events.
- Default log level: warning.
- Developer flag enables debug logs.
- Never log learner answers unless an explicit local debugging option is enabled.
- Log content validation failures with file and exercise ID.
- Include an `Export Diagnostics` action that writes version, platform, content version, and recent errors without progress details unless selected.

---

## 21. Packaging and release engineering

### 21.1 Platforms

Required release artifacts:

- Linux AppImage or equivalent portable package.
- Linux `.deb` package.
- Windows installer.
- macOS application bundle when signing resources are available.

### 21.2 Release rules

- Reproducible lockfile.
- Version embedded in app and diagnostics.
- Changelog.
- Database migration tests from every supported prior release.
- Content validation before packaging.
- Smoke test packaged binary, not only `cargo run`.
- Generate SHA-256 checksums for release artifacts.

### 21.3 Offline guarantee

The packaged application shall include:

- built-in curriculum;
- command registry;
- required icon assets;
- required redistributable math font assets;
- database migrations.

No CDN or first-run download may be required for core functionality.

---

## 22. Suggested repository layout

```text
latex-typing-game/
├── Cargo.toml
├── Cargo.lock
├── README.md
├── LICENSE
├── rust-toolchain.toml
├── crates/
│   ├── tutor_app/
│   │   └── src/
│   │       ├── main.rs
│   │       ├── app.rs
│   │       ├── routes.rs
│   │       ├── screens/
│   │       ├── widgets/
│   │       ├── theme/
│   │       └── accessibility/
│   ├── tutor_core/
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── action.rs
│   │       ├── model.rs
│   │       ├── reducer.rs
│   │       ├── session/
│   │       ├── mastery/
│   │       ├── selection/
│   │       ├── scoring/
│   │       └── achievements/
│   ├── tutor_latex/
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── source/
│   │       ├── macro_profile/
│   │       ├── syntax/
│   │       ├── normalize/
│   │       ├── compare/
│   │       ├── diagnostic/
│   │       └── capability.rs
│   ├── tutor_renderer_ratex/
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── adapter.rs
│   │       ├── lower.rs
│   │       ├── paint_egui.rs
│   │       ├── hit_regions.rs
│   │       ├── fonts.rs
│   │       ├── cache.rs
│   │       └── capability_probe.rs
│   ├── tutor_content/
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── load.rs
│   │       ├── validate.rs
│   │       ├── index.rs
│   │       └── model.rs
│   ├── tutor_storage/
│   │   └── src/
│   │       ├── lib.rs
│   │       ├── database.rs
│   │       ├── migration.rs
│   │       ├── repository.rs
│   │       └── export.rs
│   └── tutor_document_tectonic/
│       └── src/
│           ├── lib.rs
│           ├── bundle.rs
│           ├── compile.rs
│           └── sandbox.rs
├── content/
│   ├── commands/
│   ├── macro_profiles/
│   ├── capabilities/
│   ├── skills/
│   ├── lessons/
│   ├── challenges/
│   └── schemas/
├── corpus/
│   ├── renderer/
│   ├── negative_controls/
│   └── document_validation/
├── assets/
│   ├── icons/
│   └── fonts/
├── tests/
│   ├── fixtures/
│   ├── golden/
│   ├── capability/
│   └── integration/
├── docs/
│   ├── architecture/
│   ├── content-authoring/
│   └── adr/
└── xtask/
    └── src/main.rs
```

The Tectonic crate and document corpus may be omitted from default builds until the document track is implemented.

## 23. Implementation roadmap

### Milestone 0: Architecture skeleton

Deliver:

- Cargo workspace and CI;
- native `eframe` window;
- core action reducer;
- content loader skeleton;
- storage migrations;
- `tutor_renderer_ratex` adapter crate with pinned RaTeX dependencies;
- architecture walkthrough.

Exit gate:

- application launches offline;
- workspace quality gate passes;
- no webview or JavaScript runtime is present;
- a RaTeX sample formula can be parsed and converted into a display list in a non-GUI test.

### Milestone 1: Vertical slice

Deliver one complete exercise for `x^{2}` through the final architecture:

- TOML content;
- source-span scanner;
- RaTeX parsing and layout;
- `egui` painting;
- exact hover regions;
- answer normalization;
- persistence;
- end-to-end test.

Exit gate:

- hover and grading behavior pass;
- restart preserves progress;
- no throwaway handwritten production renderer is used.

### Milestone 2: Tutor AST, spans, and diagnostics

Deliver:

- tutor AST adapter over RaTeX parse nodes;
- original and expanded source spans;
- bounded macro profiles;
- command capability registry;
- normalization;
- precise diagnostics;
- fuzz targets.

Exit gate:

- supported grammar is documented;
- parser does not panic under fuzzing budget;
- canonical and accepted alternatives behave correctly;
- source spans remain correct across macro expansion.

### Milestone 3: Advanced renderer integration

Deliver:

- direct RaTeX DisplayList to `egui` painter;
- bundled fonts;
- node ID propagation and hit-region extraction;
- SVG golden backend;
- all required advanced notation families;
- keyboard formula-region navigation;
- renderer capability manifest.

Exit gate:

- all advanced coverage corpus formulas render correctly at required scales;
- hit regions remain aligned;
- no built-in formula uses an unsupported capability;
- performance targets are met.

### Milestone 4: Full learning loop

Deliver:

- Tutorial, Learning, Challenge, Endless, Focus Practice;
- mastery and review scheduling;
- results and progress screens;
- achievements.

Exit gate:

- every mode meets acceptance tests;
- adaptive selection is deterministic under fixed seed.

### Milestone 5: Advanced curriculum completion

Deliver:

- minimum v1 lesson, exercise, and reference quantities;
- advanced mathematics and physics tracks;
- command reference;
- content authoring guide;
- content validator;
- at least 500-formula renderer corpus.

Exit gate:

- all content validates;
- no unsupported syntax in built-in exercises;
- every coverage-matrix row has fixtures;
- at least one independent content review is completed.

### Milestone 6: Optional document backend

Deliver:

- feature-gated Tectonic integration;
- pinned local bundle;
- safe document fixture wrapper;
- PDF preview pipeline for document-track lessons;
- differential compilation tests.

Exit gate:

- no runtime package download occurs;
- document compilation cannot access arbitrary files or shell commands;
- disabling the feature removes the dependency without changing math lessons.

### Milestone 7: Release hardening

Deliver:

- packaging;
- migration tests;
- accessibility audit;
- performance audit;
- offline smoke tests;
- checksums and release notes.

Exit gate:

- packaged binary passes clean-machine test;
- no network required;
- no critical accessibility or data-loss defects.

## 24. Major risks and mitigations

### Risk 1: Native math rendering becomes the entire project

Mitigation:

- use RaTeX as the production parser, layout engine, and display-list generator;
- keep all renderer integration behind `tutor_renderer_ratex`;
- do not rebuild TeX box layout from scratch;
- use a temporary simple renderer only as a disposable spike;
- require advanced coverage through corpus tests rather than ad hoc renderer work;
- use Tectonic only as an optional compatibility/document backend.

### Risk 2: A young renderer dependency changes or contains coverage gaps

Mitigation:

- pin the complete RaTeX crate family to one release set;
- isolate it behind a tutor-owned adapter;
- maintain capability and golden corpora;
- require reviewed diffs for upgrades;
- permit a narrowly scoped pinned patch for source spans and node IDs;
- keep `katex-rs`, upstream KaTeX fixtures, and optional Tectonic compilation as differential references.

### Risk 3: Equivalent-answer logic accepts wrong expressions

Mitigation:

- use structural syntax-tree comparison;
- keep equivalence rules narrow and explicit;
- require content-authored alternatives for ambiguous cases;
- include negative-control tests.

### Risk 4: Hover regions do not match rendered constructs

Mitigation:

- derive hit regions from the exact layout tree;
- never author independent screen coordinates;
- include debug overlay and golden tests;
- use syntax node IDs through parse, layout, and tooltip layers.

### Risk 5: Architecture becomes too fragmented for a learner

Mitigation:

- limit workspace to the specified crates;
- keep crate APIs narrow;
- include architecture diagrams and walkthrough docs;
- avoid async and service-locator patterns;
- implement one vertical slice before further abstraction.

### Risk 6: Gamification harms learning

Mitigation:

- no score pressure in Tutorial and Learning Modes;
- hints remain available where appropriate;
- progress reports skill evidence, not only points;
- timers are optional outside challenges;
- achievements reward practice milestones, not compulsive use.

---

## 25. Definition of done for v1.0

The application is done only when all are true:

- Native Rust desktop application launches on supported platforms.
- No browser shell or JavaScript is required.
- Four reference modes are implemented, plus Focus Practice.
- Hover-to-reveal syntax works for every built-in Learning Mode exercise.
- Whole-expression guide is available where specified.
- At least 750 exercises validate and render.
- The advanced coverage matrix is satisfied for graduate mathematics and physics notation.
- The renderer corpus contains at least 500 reviewed formulas with complete node-to-region mapping.
- Structural grading accepts documented equivalents and rejects negative controls.
- Mastery and review scheduling persist across restart.
- Keyboard-only completion of all core flows is possible.
- Full test, lint, format, fuzz-smoke, and content validation gates pass.
- Packaged application works offline on a clean machine.
- Database migration and progress export/import tests pass.
- The architecture walkthrough is sufficient for a Rust learner to trace one answer from input, through parsing and grading, into persistence and UI feedback.

---

## 26. First build slice recommended to the implementation agent

Build exactly this before expanding scope:

1. Native `eframe` application with Home and Session routes.
2. One lesson loaded through the real content loader.
3. Expression: `x^{2}`.
4. Tutor source scanner that records spans for `x`, `^`, and `{2}`.
5. `ratex-parser` plus `ratex-layout` invoked through `tutor_renderer_ratex`.
6. RaTeX display list painted in `egui`.
7. Tutor node IDs mapped to hit regions for `x` and `^{2}`.
8. Hover tooltip showing exact original fragments.
9. Answer input and structural comparison.
10. SQLite attempt persistence.
11. Unit tests for spans, renderer adapter, hover mapping, grading, reducer, and storage.
12. One end-to-end integration test.

Do not build achievements, adaptive selection, packaging, or the full curriculum until this vertical slice is complete and clean. Do not invest in a handwritten production math renderer before proving that the RaTeX adapter can support the tutor mapping contract.

## 27. Source notes

[^ref-game]: LaTeX Typing Tutor public interface, accessed 2026-08-06: https://latextypingtutor.ca/
[^eframe]: `eframe` documentation, accessed 2026-08-06: https://docs.rs/eframe/latest/eframe/
[^egui]: `egui` repository and architecture, accessed 2026-08-06: https://github.com/emilk/egui
[^ratex]: RaTeX repository and architecture, accessed 2026-08-06: https://github.com/erweixin/RaTeX
[^katex-rs]: `katex-rs` repository, accessed 2026-08-06: https://github.com/katex-rs/katex-rs
[^pulldown]: `pulldown-latex` documentation, accessed 2026-08-06: https://docs.rs/pulldown-latex/latest/pulldown_latex/
[^tectonic]: Tectonic crate documentation, accessed 2026-08-06: https://docs.rs/tectonic/latest/tectonic/

![TeXterity Banner](/assets/texterity-banner.png)

TeXterity is a native, offline-first desktop game for learning to type LaTeX used in
graduate mathematics and physics. It is written in Rust with `eframe`/`egui` and uses
RaTeX for production parsing, layout, and display-list generation.

The defining interaction is source-linked formula teaching: every pedagogical region
in a rendered prompt retains its canonical byte span. Hovering or keyboard-focusing a
region reveals the exact source fragment that produced it. Grading uses a tutor-owned
syntax tree, so safe syntax variants such as `x^2` and `x^{2}` can be equivalent without
confusing mathematical equivalence with LaTeX fluency.

## Run

```bash
cargo run -p tutor_app --bin texterity
```

The application stores progress in the platform data directory. Set
`TEXTERITY_DATA_DIR` to use an explicit directory for testing or portable operation.
No account, network connection, browser, JavaScript runtime, webview, or system TeX
installation is required.

## Verify

```bash
cargo fmt --check
cargo clippy --workspace --all-targets --all-features -- -D warnings
cargo test --workspace --all-features
cargo doc --workspace --no-deps
python3 tools/generate_builtin_content.py --check
python3 scripts/audit-runtime-boundaries.py
cargo xtask verify --release
```

CI executes every benchmark budget and compiles all six libFuzzer targets. See
[performance verification](docs/PERFORMANCE.md), [fuzzing](fuzz/README.md), and
[release packaging](packaging/README.md) for the corresponding local commands.
The [acceptance matrix](docs/ACCEPTANCE_STATUS.md) traces every normative
`AT-001` through `AT-026` contract to its automated and packaged-host evidence.

See [the architecture walkthrough](docs/architecture/WALKTHROUGH.md) to trace a learner
answer from the native input widget through scanning, structural grading, the state
reducer, SQLite persistence, and UI feedback. Content authors should start with
[the content guide](docs/content-authoring/GUIDE.md).

## Architecture boundaries

- `tutor_core`: deterministic game and learning-domain state.
- `tutor_latex`: source spans, tutor syntax, macros, grading, diagnostics.
- `tutor_renderer_ratex`: the only crate allowed to import RaTeX.
- `tutor_content`: immutable built-in/custom content indexes and validation.
- `tutor_storage`: synchronous SQLite repositories and atomic JSON interchange.
- `tutor_app`: native `eframe` UI and effect execution.
- `xtask`: content, corpus, architecture, packaging, and quality gates.

The complete normative product specification is preserved in
[`latex_typing_game_spec`](latex_typing_game_spec/README.md).

## License

MIT. Bundled KaTeX fonts are supplied by the pinned `ratex-katex-fonts` dependency and
retain their upstream license metadata.

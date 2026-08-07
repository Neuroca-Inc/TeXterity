# Content authoring guide

Built-in and custom packs use stable lowercase IDs. Released IDs are immutable. A
semantic exercise change receives a new ID or major content version.

Every exercise declares canonical LaTeX, target skills, difficulty, response-time
target, allowed modes, and required renderer capabilities. Alternatives must be
authored deliberately; the grader does not infer mathematical equivalence.

Run validation before opening a pull request:

```bash
cargo xtask validate-content
cargo xtask verify-corpus
```

Built-in lesson structures are authored explicitly in
`tools/authored_formulas.py`; `tools/generate_builtin_content.py` deterministically
materializes the checked-in catalog, 500-formula corpus, and 100 negative
controls. Run it without arguments after reviewing an authored change, then run
it with `--check` to prove that the checked-in assets are current. Numeric or
whitespace padding does not count as a distinct reviewed formula.

Validation rejects duplicate IDs, unknown skills or commands, prerequisite cycles,
unsafe paths, oversized fields, unsupported/validation-only live capabilities, parse
or layout failures, missing hit regions, and challenge/pool references that do not
resolve.

Safe macros are versioned application assets. They have fixed argument signatures,
bounded recursion and output, and expansions composed only from approved native
capabilities. Custom packs cannot define executable TeX macros.

For each new notation family, add a command or environment reference, a capability
entry, at least one curriculum exercise, accepted and rejected grading fixtures, and a
renderer-corpus formula. A construct is supported only when parsing, layout, native
painting, exact-span hover, guide extraction, grading, diagnostics, and regression
evidence all pass.

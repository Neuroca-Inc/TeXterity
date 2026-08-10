# Content authoring guide

Built-in and custom packs use stable lowercase IDs. Released IDs are immutable. A
semantic exercise change receives a new ID or major content version.

Every exercise declares canonical LaTeX, target skills, difficulty, response-time
target, allowed modes, required renderer capabilities, and a `prompt_contract`.
Alternatives must be authored deliberately; the grader accepts only structural
equivalence, reviewed Learning aliases, and authored alternatives.

Choose the prompt contract from what the learner can actually know:

- `visual_reconstruction` when the rendered prompt determines the skill. Invisible,
  nonessential spacing commands and harmless spellings must not be guessed.
- `syntax_objective` when the lesson teaches a source construct such as explicit
  grouping, a named spacing command, or an environment. Give a learner-visible
  instruction and typed requirements whose selectors identify the exact canonical
  construct sites.
- `exact_source` only for a deliberate transcription exercise. Supply a visible
  instruction, use `strictness_override = "exact_source"`, provide no alternatives,
  and limit it to Tutorial, Learning, and Focus.

Skills use `evidence = "visible_structure"` or `"source_objective"`. A hard build
invariant forbids a visual-reconstruction exercise from crediting a source-objective
skill. A structurally correct answer receives that skill's evidence only after it
demonstrates every required construct at the corresponding tree location. Global
token counts are insufficient: moving `\quad` to another gap or moving braces to a
repeated sibling must fail.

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
or layout failures, missing hit regions, invalid prompt contracts, unresolved or
mis-typed source selectors, alternatives that violate an objective, and challenge or
pool references that are missing or disallowed by mode.

The generated negative controls include a target-skill counterfactual for every
built-in source-objective skill. When adding one of these skills, add a control that
removes, substitutes, or relocates the construct while preserving the surrounding
mathematical structure; the required-objective grader must reject it. Also retain a
positive structural-equivalence test where the syntax is not pedagogically relevant.

Safe macros are versioned application assets. They have fixed argument signatures,
bounded recursion and output, and expansions composed only from approved native
capabilities. Custom packs cannot define executable TeX macros.

For each new notation family, add a command or environment reference, a capability
entry, at least one curriculum exercise, accepted and rejected grading fixtures, and a
renderer-corpus formula. A construct is supported only when parsing, layout, native
painting, exact-span hover, guide extraction, grading, diagnostics, and regression
evidence all pass.

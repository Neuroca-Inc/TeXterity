# Curriculum Smoke Audit (1.1.0)

## Decision

**Pass.** The regenerated content-v2 catalog now tells the learner when source
syntax is the objective, grades that disclosed objective, and reserves exact
spelling for a visibly labeled exact-source drill. No remaining learner-facing
curriculum or formula-rendering defect was found in the reviewed sample.

This audit covered 146 formulas through the real tutor-LaTeX -> profile-aware
RaTeX pipeline: the same four checkpoints (`.001`, `.006`, `.014`, `.021`) from
all 36 lessons (144 formulas), plus the two remediated physical-constant prompts
(`advanced-physics.units.004` and `.005`). The audit was performed on
2026-08-10 against the current regenerated worktree catalog.

## Pre-remediation findings and correction

| Finding | Why it mattered | Corrected evidence |
| --- | --- | --- |
| The catalog had no prompt-contract or skill-evidence distinction. | A rendered formula could not tell the learner that invisible source syntax would earn mastery. | Every exercise now declares one contract: 588 visual reconstruction, 160 syntax objective, and 8 exact source. |
| Explicit groups were normalized away while the grouping lesson credited `syntax.braces`. | A learner could omit the taught braces and still receive independent mastery. | A disclosed group selector and source requirement now reject `x+z` for canonical `{x+z}`; the real-UI counterfactual leaves independent correct attempts at zero. |
| Spacing commands affected comparison without a disclosed source objective. | The learner had to guess whether an invisible `\quad`/`\qquad` spelling was required. | Normal visual reconstruction ignores nonessential spacing; source-objective prompts name and anchor the required spacing command. Invisible spacing receives a presentation-only gap overlay. |
| Exact spelling had no distinct learner-facing drill. | Equivalent-looking formulas could not fairly be graded as transcription. | One exercise in each source-level family is labeled `EXACT-SOURCE DRILL`, shows canonical source, uses exact-source strictness, and is limited to Tutorial, Learning, and Focus. |
| Two Units and Astrophysics formulas did not use `\pu`, and the first repaired physical constant exposed a unit-power mapping defect after scientific notation. | The lesson could credit the units skill without demonstrating its syntax; `kg-1` could also lose its source-linked region. | `.004` and `.005` now teach `\pu` physical constants. The native mapping regression proves `m3`, `kg-1`, and `s-2` remain mapped after `6.674e-11`; see the [renderer audit](RENDERING_AUDIT.md). |

## Coverage and invariants

The fixed 144-formula matrix contains 112 visual, 24 syntax-objective, and all
8 exact-source drills. It uses `math.default` for 136 formulas and
`physics.quantum` for 8. The two supplemental unit prompts use `math.default`,
bringing the full reviewed set to 146 formulas.

For each reviewed formula, the audit compared the canonical source with its
native render, contract instruction, requirement label, resolved selector,
source fragment, mode eligibility, accepted alternatives, and native mapping.
The fixed matrix produced 1,641 display items and 2,660 source-linked hit
regions; its keyboard-region count was also 2,660. Including the two unit
repairs produced 1,675 display items and 2,681 hit regions. Every hit region
owned display items and sliced a valid authored-source span.

All 144 matrix PNGs contained visible ink. At a 52-point export size, the
smallest measured canvas inset was 16 px left, 16 px top, 18 px right, and
16 px bottom, so none of the reviewed formula ink touched or crossed a canvas
edge. Visual review found no missing glyph, clipped delimiter, collapsed row,
misplaced script, baseline collision, or quantum-profile expansion leak.

There are exactly eight source-evidence skills:

- `syntax.braces`
- `skill.foundation.delimiters`
- `skill.intermediate.text-spacing`
- `skill.intermediate.matrices`
- `skill.intermediate.cases`
- `skill.intermediate.aligned`
- `skill.advanced-physics.chemistry`
- `skill.advanced-physics.units`

Each has 20 syntax-objective exercises, one exact-source exercise, and zero
visual-only exercises. The 26 reviewed syntax prompts contained 40 resolved
requirements: 38 had direct rendered hit regions, while the two invisible
spacing requirements used the tested sibling-gap overlay. The eight generated
counterfactual controls cover grouping, delimiters, spacing, matrices, cases,
alignment, chemistry, and units.

Contract behavior is internally consistent:

- Visual reconstruction is available in all five modes. Ten authored harmless
  alternatives remain visual-only; the real workbench accepts `x^2` for
  `x^{2}`.
- Syntax objectives are available in all five modes, show `SOURCE OBJECTIVE`
  plus human-readable requirements, and accept structural equivalence only
  when the required source construct remains demonstrated.
- Exact-source drills have no alternatives, show the canonical source, use
  exact-source strictness, and are excluded from Challenge and Endless.

No contract/mode/strictness/alternative violation was found across all 756
exercises.

## Per-lesson smoke ledger

Checkpoint order in every row is `.001 / .006 / .014 / .021`. `V` means visual
reconstruction, `S` means disclosed syntax objective, and `E` means exact
source.

### Foundation

| Lesson | Contracts | Human review outcome |
| --- | --- | --- |
| `foundation.grouping` | S / S / E / S | Pass: invisible braces are disclosed, highlighted, and preserved in the hover fragment; exact source is shown for `.014`. |
| `foundation.superscript` | V / V / V / V | Pass: single, negative, fractional, and mixed powers are legible; harmless `x^2` equivalence remains accepted. |
| `foundation.subscript` | V / V / V / V | Pass: simple, numeric, limit-bearing, and mixed subscripts retain clear attachment. |
| `foundation.fractions` | V / V / V / V | Pass: simple, compound, nested, and derivative fractions retain bars and baselines. |
| `foundation.roots` | V / V / V / V | Pass: simple, compound, fractional, indexed, and absolute-value radicals are not clipped. |
| `foundation.operators` | V / V / V / V | Pass: sum/product limits, infimum, and contour/integral operators retain their authored placement. |
| `foundation.delimiters` | S / S / E / S | Pass: `\left`/`\right` objectives name both commands and resolve to the intended scalable-delimiter regions. |
| `foundation.relations` | V / V / V / V | Pass: inequalities, equivalence, implications, inclusions, and arrows remain visually distinct. |
| `foundation.accents` | V / V / V / V | Pass: hats, wide accents, cancellation, and underbrace annotation retain clear ownership. |

### Intermediate

| Lesson | Contracts | Human review outcome |
| --- | --- | --- |
| `intermediate.text-spacing` | S / S / E / S | Pass: text/style/spacing requirements are named; invisible spacing receives a gap overlay without changing rendered LaTeX. |
| `intermediate.matrices` | S / S / E / S | Pass: matrix variants, delimiters, cells, and mixed review selectors remain aligned and source-specific. |
| `intermediate.cases` | S / S / E / S | Pass: cases and array environments expose the required environment spelling while rows and columns remain legible. |
| `intermediate.aligned` | S / S / E / S | Pass: aligned/tagged rows and the proof-tree exact drill render without selector or row-ownership drift. |
| `intermediate.derivatives` | V / V / V / V | Pass: ordinary, higher, covariant, and mixed partial derivatives retain numerator/denominator grouping. |
| `intermediate.integrals` | V / V / V / V | Pass: bounds, paths, functional integrals, surfaces, and double integrals retain their authored limits. |
| `intermediate.series` | V / V / V / V | Pass: sums, asymptotics, factorial denominators, and limit-superior notation remain unambiguous. |
| `intermediate.probability` | V / V / V / V | Pass: blackboard glyphs, conditional probability, entropy, expectation, and covariance are intact. |
| `intermediate.optimization` | V / V / V / V | Pass: argmin/argmax limits, constrained optimization, boundary evaluation, and PDE notation remain legible. |

### Advanced mathematics

| Lesson | Contracts | Human review outcome |
| --- | --- | --- |
| `advanced-math.sets-logic` | V / V / V / V | Pass: set operations, implications, quotient notation, and comprehension braces remain distinct. |
| `advanced-math.algebra` | V / V / V / V | Pass: quotient/product groups, exact sequences, indices, and endomorphism subscripts are intact. |
| `advanced-math.categories` | V / V / V / V | Pass: functor arrows, composition, natural transformations, opposites, and bold category names render cleanly. |
| `advanced-math.number-theory` | V / V / V / V | Pass: congruences, Euler products, divisibility, inverses, and modular qualifiers retain grouping. |
| `advanced-math.manifolds` | V / V / V / V | Pass: charts, maps, tangent bundles, differentials, and metric indices remain readable. |
| `advanced-math.forms` | V / V / V / V | Pass: differential-form degrees, wedge products, direct sums, pullbacks, and coordinate forms remain intact. |
| `advanced-math.topology` | V / V / V / V | Pass: fundamental groups, homology sequences, cohomology, and Euler characteristic notation remain aligned. |
| `advanced-math.functional` | V / V / V / V | Pass: norms, direct sums, inner products, and spectrum notation preserve paired delimiters and subscripts. |
| `advanced-math.special` | V / V / V / V | Pass: transform symbols, improper-integral limits, polynomial indices, Laplace notation, and fractions are intact. |

### Advanced physics

| Lesson | Contracts | Human review outcome |
| --- | --- | --- |
| `advanced-physics.tensors` | V / V / V / V | Pass: upper/lower index attachment and mixed tensor products remain spatially unambiguous. |
| `advanced-physics.relativity` | V / V / V / V | Pass: covariant derivatives, connection/curvature indices, ellipsis, and Friedmann fraction render cleanly. |
| `advanced-physics.quantum-states` | V / V / V / V | Pass: `physics.quantum` macros render their primitives while hover retains the exact authored macro fragment. |
| `advanced-physics.quantum-operators` | V / V / V / V | Pass: hats, commutators, daggers, graded brackets, and ket actions preserve source ownership. |
| `advanced-physics.qft` | V / V / V / V | Pass: path-integral symbols, measures, actions, products, barred fields, and indices remain intact. |
| `advanced-physics.classical` | V / V / V / V | Pass: variational derivatives, Hamilton equations, Poisson brackets, and trigonometric powers remain legible. |
| `advanced-physics.continuum` | V / V / V / V | Pass: vector operators, material derivatives, thermodynamic inequalities, and statistical products are not clipped. |
| `advanced-physics.chemistry` | S / S / E / S | Pass: every prompt demonstrates `\ce`; charges, arrows, isotopes, stoichiometry, and equilibrium remain mapped. |
| `advanced-physics.units` | S / S / E / S | Pass: every prompt demonstrates `\pu`; reciprocal units and scientific exponents render and map correctly. Supplemental `.004`/`.005` verify the repaired constants. |

## Reviewed visual evidence

- [Foundation contact sheet](assets/curriculum-audit-foundation.png)
- [Intermediate contact sheet](assets/curriculum-audit-intermediate.png)
- [Advanced mathematics contact sheet](assets/curriculum-audit-advanced-math.png)
- [Advanced physics contact sheet](assets/curriculum-audit-advanced-physics.png)
- [Targeted Units and Astrophysics remediation](assets/curriculum-audit-units-remediation.png)

<details>
<summary>Foundation (36 reviewed formulas)</summary>

![Foundation curriculum smoke contact sheet](assets/curriculum-audit-foundation.png)

</details>

<details>
<summary>Intermediate (36 reviewed formulas)</summary>

![Intermediate curriculum smoke contact sheet](assets/curriculum-audit-intermediate.png)

</details>

<details>
<summary>Advanced mathematics (36 reviewed formulas)</summary>

![Advanced mathematics curriculum smoke contact sheet](assets/curriculum-audit-advanced-math.png)

</details>

<details>
<summary>Advanced physics (36 reviewed formulas)</summary>

![Advanced physics curriculum smoke contact sheet](assets/curriculum-audit-advanced-physics.png)

</details>

<details>
<summary>Corrected physical constants (2 supplemental formulas)</summary>

![Corrected units objective formulas](assets/curriculum-audit-units-remediation.png)

</details>

## Command and test evidence

| Command | Result |
| --- | --- |
| `python3 tools/generate_builtin_content.py --check` | Pass: all 3 generated assets current. |
| `cargo xtask validate-content --release` | Pass: 36 lessons, 756 exercises, 250 reference entries, 20 challenges, 6 pools, and 1,088 formula sources passed the native pipeline. |
| `cargo xtask verify-corpus --release` | Pass: 500 renderer formulas, 100 negative controls, 36 raster families, 4,272 display items, and 7,020 hit regions. |
| `cargo test -p tutor_latex --test objective_grading --locked` | Pass: 15/15 objective, counterfactual, equivalence, anchoring, exact-wrapper, and diagnostic tests. |
| `cargo test -p tutor_app --locked representative_curriculum_contracts_submit_through_real_workbench_ui` | Pass: spacing, environments, advanced math, chemistry, units, and quantum profile submitted through the real workbench. |
| Four focused real-UI contract tests | Pass: complete fresh-profile grouping tutorial, reject brace-free mastery, accept harmless visual equivalence, and reject then accept exact-source transcription. |
| `cargo test -p tutor_app --locked formula::tests` | Pass: 3/3 exact authored fragment and objective-overlay tests. |
| Temporary native audit helper using the workspace crates | Pass: 146/146 profile-aware renders, with the counts and mapping assertions reported above. |

## Evidence limits

The contact sheets verify native formula output and the ledger verifies its
content/mapping contract; they do not by themselves establish complete WCAG or
screen-reader conformance. The real egui harness verifies visible objective
labels, exact-source disclosure, formula hover fragments, canonical submission,
and persisted mastery behavior. Keyboard focus order, high-contrast themes,
200% scaling, and assistive-technology behavior remain part of the separate UI
and accessibility release gates.

The human visual sample is four fixed formulas per lesson plus two targeted
repairs, not all 756 exercise renders. That sampling is backed by native
validation of all 1,088 catalog formula sources and the independent 500-formula
renderer corpus.

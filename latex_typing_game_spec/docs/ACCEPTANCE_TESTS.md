# Acceptance Tests

These are product-level tests. Unit tests alone do not satisfy them.

## AT-001 Native application

**Given** a clean supported desktop system  
**When** the packaged application is launched  
**Then** it opens as a native window  
**And** no browser, webview, JavaScript runtime, or network connection is required.

## AT-002 Exact hover fragment

**Given** Learning Mode displays

```latex
\sum_{n=1}^{\infty} \frac{1}{n^{2}}
```

**When** the pointer rests over the upper limit  
**Then** the tooltip shows `^{\infty}`  
**And** identifies it as the upper limit or superscript  
**And** does not reveal the entire expression.

## AT-003 Enclosing construct selection

**Given** the same formula  
**When** the pointer rests over the exponent `2` while `Shift` is held  
**Then** the selected enclosing construct advances from `^{2}` to `n^{2}` or the nearest configured parent.

## AT-004 Whole guide

**Given** guide use is allowed  
**When** the learner activates `Show Guide`  
**Then** the full canonical source is shown with syntax highlighting  
**And** the event is recorded as a whole-guide hint  
**And** the answer field is not modified automatically.

## AT-005 Safe equivalent syntax

**Given** the target is `x^{2}` in Learning strictness  
**When** the learner submits `x^2`  
**Then** the answer is accepted.

## AT-006 Wrong construct rejected

**Given** the target uses `\cdot`  
**When** the learner submits `\times`  
**And** the exercise does not list it as an accepted alternative  
**Then** the answer is rejected with a localized construct mismatch.

## AT-007 Brace diagnostic

**Given** the target is `\frac{1}{2}`  
**When** the learner submits `\frac{1{2}`  
**Then** the app reports a brace mismatch  
**And** highlights the smallest reliable learner-source span  
**And** does not show an internal parser trace.

## AT-008 Challenge integrity

**Given** a timed challenge is in progress  
**When** the learner uses any syntax-revealing hint  
**Then** the run is marked assisted  
**And** its time is not eligible for the clean best-time record.

## AT-009 Deterministic endless selection

**Given** identical profile state, content version, and random seed  
**When** two endless sessions generate 100 exercises  
**Then** the exercise ID sequences are identical.

## AT-010 Anti-repeat behavior

**Given** the endless pool has at least six eligible exercises  
**When** exercises are selected  
**Then** no exercise repeats within the previous five selections.

## AT-011 Persistence

**Given** the learner completes an exercise  
**When** the application is closed and reopened  
**Then** the attempt, lesson progress, and affected skill mastery remain present.

## AT-012 Export/import

**Given** a profile with progress  
**When** the profile is exported, reset, and imported  
**Then** all documented progress fields are restored  
**And** import failure cannot leave a partial profile.

## AT-013 Keyboard-only learning

**Given** no mouse is used  
**When** the learner navigates formula regions, opens a tooltip, types an answer, submits, and advances  
**Then** the lesson can be completed fully by keyboard.

## AT-014 Scaling

**Given** UI scale is set to 200%  
**When** a formula is displayed and hovered  
**Then** glyphs remain sharp enough for normal use  
**And** hit regions remain aligned  
**And** required controls remain reachable at the minimum supported window size.

## AT-015 Offline operation

**Given** networking is disabled  
**When** the application starts and a full built-in lesson is completed  
**Then** no feature required by that lesson fails or blocks on a download.

## AT-016 Untrusted input resilience

**Given** arbitrary UTF-8 input up to the configured maximum  
**When** it is lexed, parsed, normalized, diagnosed, and submitted  
**Then** the application does not panic, hang, execute code, or launch a process.

## AT-017 Content validation

**Given** a custom lesson pack contains a prerequisite cycle  
**When** validation runs  
**Then** the pack is rejected with the cycle path  
**And** built-in content remains usable.

## AT-018 No accidental progress erasure

**Given** a profile has progress  
**When** the learner selects reset  
**Then** the app names the scope and requests confirmation  
**And** canceling preserves all data.


## AT-019 Advanced renderer corpus

**Given** the reviewed 500-formula graduate mathematics and physics corpus  
**When** the release renderer processes it  
**Then** every formula parses, lays out, paints, and produces complete node-linked hit regions  
**And** no formula silently degrades to plain text.

## AT-020 Multiline derivation

**Given** an `align` or `aligned` derivation with relation alignment, row breaks, tags, and `\notag`  
**When** it is displayed  
**Then** alignment points, row baselines, and equation tags are correct  
**And** hovering each row reveals only that row or its selected subconstruct.

## AT-021 Tensor and differential-geometry notation

**Given** a tensor-heavy expression containing nested upper and lower indices, covariant derivatives, contractions, accents, and scalable delimiters  
**When** it is rendered and hovered  
**Then** scripts do not collide  
**And** every index group maps to its exact source span.

## AT-022 Quantum notation

**Given** a lesson using bra-ket notation, commutators, operators, expectation values, and a safe macro profile  
**When** the learner hovers the notation  
**Then** the app can show the original macro spelling and its primitive expansion  
**And** grading follows the lesson's declared canonical policy.

## AT-023 Chemistry and units

**Given** formulas using `\ce` and `\pu`  
**When** they are displayed  
**Then** chemistry arrows, charges, stoichiometric indices, values, and units render correctly  
**And** all pedagogical regions map to source fragments.

## AT-024 Renderer capability enforcement

**Given** built-in content references a command marked `unsupported` or `tectonic-validation-only`  
**When** content validation runs  
**Then** the release build fails with the exact exercise ID and capability gap.

## AT-025 Renderer upgrade gate

**Given** the pinned RaTeX release set changes  
**When** CI runs  
**Then** the full golden, capability, mapping, and performance suites execute  
**And** unreviewed output or mapping differences fail the build.

## AT-026 Optional Tectonic isolation

**Given** the application is built without the document feature  
**When** all native math lessons run  
**Then** no Tectonic code, bundle, process, or network request is required.

# Implementation and acceptance status

TeXterity was implemented in five dependency-ordered phases: establish the
native/offline crate boundaries; prove the source-to-span-to-layout-to-hit
region vertical slice; add the pure game reducer, grading, and transactional
persistence; build the complete curriculum and desktop UI; then harden corpus,
performance, packaging, and supply-chain gates. Each phase is represented by a
workspace crate or an executable release gate rather than an unchecked design
claim.

## Revision 1.1 remediation contract

Prompt observability and answer strictness are now separate data contracts. Every
generated exercise is one of:

- `VisualReconstruction`: the rendered mathematical structure is the task, and
  reviewed harmless source variants remain acceptable;
- `SyntaxObjective`: learner-visible instructions and presentation-only overlays
  identify source syntax that the rendering cannot determine, while typed
  brace/command/environment requirements identify the exact canonical node where
  that syntax must be demonstrated; or
- `ExactSource`: the canonical source is shown as a deliberate transcription
  drill, exact-source grading is enabled, and scored Challenge/Endless pool use is
  forbidden.

Skills also declare `VisibleStructure` or `SourceObjective` evidence. Catalog
validation rejects a visual-only prompt that credits a source-objective skill,
empty or unresolved objective selectors, requirements whose skill/type does not
match the selected node, accepted alternatives that bypass the objective, and an
exact-source prompt/strictness/mode mismatch. The current generated distribution
is 588 visual reconstructions, 160 syntax objectives, and 8 exact-source drills.

The following remediation requirements are executable acceptance contracts rather
than editorial claims:

| Requirement | Status | Enforced evidence |
|---|---|---|
| Source-only grouping | Automated | `objective_grading::explicit_group_objective_rejects_an_ungrouped_counterfactual`, `validate::naked_visual_prompt_cannot_credit_source_evidence`, and `app::brace_free_counterfactual_is_rejected_without_independent_mastery` prove that brace-free structure cannot earn `syntax.braces`. |
| Ambiguous spacing | Automated | `objective_grading::normal_reconstruction_ignores_ambiguous_explicit_spacing`, `spacing_objective_requires_the_named_raw_command`, and `moving_a_required_spacing_command_does_not_satisfy_its_anchor` separate visual equivalence from the named, positioned source objective. |
| Benign structural equivalence | Automated | `objective_grading::ordinary_reconstruction_keeps_benign_grouping_equivalence` and `app::visual_reconstruction_accepts_equivalent_superscript_source_through_ui` retain `x^2`/`x^{2}`-style learning equivalence when braces are not the objective. |
| Exact transcription | Automated | `objective_grading::exact_source_rejects_additional_outer_math_delimiters` proves that `$...$`, `\(...\)`, and `\[...\]` wrappers are additional source in an exact drill; the egui exact-source flow rejects an equivalent spelling before accepting the displayed canonical text. |
| Objective-aware mastery | Automated | Source requirements are evaluated only after structural matching and are anchored to the selected canonical leaf/interval; an unmet requirement yields a localized source-objective diagnostic and no independent correct attempt. |
| Typed counterfactual coverage | Automated | `xtask::corpus::negative` reads typed source requirements from the generated controls, proves canonical acceptance and altered-source rejection, and fails if any `SourceObjective` skill lacks a target-skill counterfactual. |
| Product UI journey | Automated | `app::fresh_profile_completes_grouping_tutorial_through_the_real_ui` drives Home -> lesson -> brief -> fragment -> production -> hover -> editor -> feedback -> persisted mastery -> next exercise. `app::representative_curriculum_contracts_submit_through_real_workbench_ui` covers spacing, matrix/aligned environments, advanced mathematics, chemistry, physical units, and original-source quantum hover through the actual egui surface. |
| Reviewed rendering baseline | Automated | The 500 SVG, 36 PNG, 36 overlay, and manifest baseline is checked in and byte-exact. `physical_constant_units_map_powers_after_scientific_notation` covers the corrected unit-power ownership defect; manifest mismatch diagnostics name changed JSON paths and visual byte/hash differences. |
| Single release version | Automated | `release::checked_in_package_metadata_matches_cargo` and `package_scripts_delegate_version_selection_to_xtask` require both package scripts and platform metadata to use `cargo xtask release-version`; `TEXTERITY_VERSION` is tested only as an equality assertion. |

This matrix traces the normative `AT-001` through `AT-026` contracts to current
evidence. “Automated” means the deterministic contract is enforced in the
repository. “Mixed” means its deterministic portion is automated and the
host/window observation remains on the release-operator checklist. The latter
cannot honestly be replaced by a unit test.

| Test | Status | Enforced evidence |
|---|---|---|
| AT-001 Native application | Mixed | `tutor_app` is an `eframe` executable; `audit-runtime-boundaries.py`, the staged `--self-check`, and `packaging/RELEASE_CHECKLIST.md` cover runtime and clean-host observation. |
| AT-002 Exact hover fragment | Automated | `renderer_contract::summation_limits_and_nested_exponent_reveal_only_the_exact_fragment`. |
| AT-003 Enclosing construct selection | Automated | The same renderer contract asserts `^{2}` advances to `n^{2}` with enclosing selection. |
| AT-004 Whole guide | Automated | `app_flow::whole_guide_records_assistance_without_inserting_source`; the session screen uses tutor-tree syntax spans. |
| AT-005 Safe equivalent syntax | Automated | `grading::safe_script_grouping_is_accepted`, `objective_grading::ordinary_reconstruction_keeps_benign_grouping_equivalence`, and the visual-reconstruction egui flow. |
| AT-006 Wrong construct rejected | Automated | `grading::cdot_and_times_are_not_silently_equivalent`. |
| AT-007 Brace diagnostic | Automated | `source::brace_error_is_localized` and `grading::brace_error_wins_over_secondary_mismatches`. |
| AT-008 Challenge integrity | Automated | `domain_behaviors::strongest_hint_persists_and_disqualifies_clean_challenge_time` plus per-run hint reset in `app_flow`. |
| AT-009 Deterministic endless selection | Automated | `domain_behaviors::fixed_seed_selection_repeats_exactly`. |
| AT-010 Anti-repeat behavior | Automated | `domain_behaviors::six_item_pool_has_five_item_anti_repeat`. |
| AT-011 Persistence | Automated | `app_flow::attempt_mastery_and_lesson_completion_survive_restart` and storage restart queries. |
| AT-012 Export/import | Automated | Lossless round trip, rejected-import rollback, and atomic file replacement tests in `tutor_storage/tests/repository.rs`. |
| AT-013 Keyboard-only learning | Mixed | Formula traversal and exact-region focus are automated; the workbench uses focus-scoped consumed shortcuts, a Tab-releasable multiline editor, named icon controls, and modal focus containment. Complete no-pointer traversal is repeated on packaged builds by the release checklist. |
| AT-014 Scaling | Mixed | `renderer_contract::point_scaling_keeps_hit_geometry_aligned`, responsive rail behavior, and reviewed route/session snapshots through 200% cover geometry/reflow; sharpness and final minimum-window reachability are packaged visual checks. |
| AT-015 Offline operation | Mixed | Embedded assets, filtered dependency audit, and staged self-check are automated; a full network-disabled lesson is a clean-host release check. |
| AT-016 Untrusted input resilience | Automated | Six libFuzzer targets, bounded parser tests, executable-macro rejection, and the 4,107-case release fuzz smoke. |
| AT-017 Content validation | Automated | `load::cyclic_custom_pack_is_rejected_without_affecting_built_ins`, including the reported cycle path. |
| AT-018 No accidental progress erasure | Mixed | Named confirmations are implemented in Settings/Progress and storage reset is tested; cancel preservation is confirmed in packaged keyboard QA. |
| AT-019 Advanced renderer corpus | Automated | The release corpus gate verifies 500 unique formulas, native vector painting, item ownership, source-linked hit regions, 36 reviewed raster/overlay families, and the checked-in byte-exact baseline. |
| AT-020 Multiline derivation | Automated | `renderer_contract::multiline_alignment_keeps_relation_columns_and_direct_hits_row_local` plus multiline corpus families. |
| AT-021 Tensor and differential geometry | Automated | Advanced renderer fixtures, exact script mapping, and the reviewed tensor/manifold corpus families. |
| AT-022 Quantum notation | Automated | `app_flow::bounded_quantum_macro_profile_renders_original_and_expanded_source` and macro provenance/security tests. |
| AT-023 Chemistry and units | Automated | `renderer_contract::chemistry_and_units_have_exact_domain_hit_regions`, `physical_constant_units_map_powers_after_scientific_notation`, domain-parser tests, and canonical submission through the egui workbench. |
| AT-024 Capability enforcement | Automated | Content validation rejects live capability gaps and unobservable/mis-typed source-objective contracts; the release gate names the failing content item. |
| AT-025 Renderer upgrade gate | Automated | `check-renderer-pin.py`, checked-in goldens, corpus/mapping tests, field-aware mismatch diagnostics, and CI performance budgets are coupled to the Cargo lock. |
| AT-026 Optional Tectonic isolation | Automated | Architecture and runtime audits forbid Tectonic outside an absent optional backend; native lessons have no document-engine dependency. |

The release quantities enforced by `cargo xtask verify --release` are 36 lessons,
at least 750 exercises, 250 reference entries, 20 challenges, 6 endless pools,
100 negative controls, 500 unique renderer formulas, and 36 raster families.
The current generated catalog contains 756 exercises, and the negative-control
gate additionally requires typed target-skill coverage for all 8 source-objective
skills.

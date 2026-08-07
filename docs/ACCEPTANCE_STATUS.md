# Implementation and acceptance status

TeXterity was implemented in five dependency-ordered phases: establish the
native/offline crate boundaries; prove the source-to-span-to-layout-to-hit
region vertical slice; add the pure game reducer, grading, and transactional
persistence; build the complete curriculum and desktop UI; then harden corpus,
performance, packaging, and supply-chain gates. Each phase is represented by a
workspace crate or an executable release gate rather than an unchecked design
claim.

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
| AT-005 Safe equivalent syntax | Automated | `grading::safe_script_grouping_is_accepted` and the app vertical-slice test. |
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
| AT-019 Advanced renderer corpus | Automated | The release corpus gate verifies 500 unique formulas, native vector painting, item ownership, source-linked hit regions, and reviewed goldens. |
| AT-020 Multiline derivation | Automated | `renderer_contract::multiline_alignment_keeps_relation_columns_and_direct_hits_row_local` plus multiline corpus families. |
| AT-021 Tensor and differential geometry | Automated | Advanced renderer fixtures, exact script mapping, and the reviewed tensor/manifold corpus families. |
| AT-022 Quantum notation | Automated | `app_flow::bounded_quantum_macro_profile_renders_original_and_expanded_source` and macro provenance/security tests. |
| AT-023 Chemistry and units | Automated | `renderer_contract::chemistry_and_units_have_exact_domain_hit_regions` and domain-parser tests. |
| AT-024 Capability enforcement | Automated | Content validation rejects live capability gaps and the release gate names the failing content item. |
| AT-025 Renderer upgrade gate | Automated | `check-renderer-pin.py`, checked-in goldens, corpus/mapping tests, and CI performance budgets are coupled to the Cargo lock. |
| AT-026 Optional Tectonic isolation | Automated | Architecture and runtime audits forbid Tectonic outside an absent optional backend; native lessons have no document-engine dependency. |

The release quantities enforced by `cargo xtask verify --release` are 36 lessons,
at least 750 exercises, 250 reference entries, 20 challenges, 6 endless pools,
100 negative controls, 500 unique renderer formulas, and 36 raster families.
The current generated catalog contains 756 exercises.

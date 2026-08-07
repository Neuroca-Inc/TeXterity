# Performance verification

TeXterity keeps performance checks executable and separate from correctness
tests. CI executes every enforced benchmark budget on the release path; release
qualification repeats them on the reference laptop below and retains the console
output with the release record.

## Reference machine

- AMD Ryzen 3 7320U, 4 cores / 8 threads
- 7 GiB usable RAM
- x86-64 Linux on local solid-state storage
- Rust 1.96.1, locked dependencies, `--release`

This is intentionally a modest laptop rather than a high-end build worker.

## Commands and enforced budgets

```sh
cargo bench -p tutor_renderer_ratex --bench native_pipeline --locked
cargo bench -p tutor_content --bench curriculum_load --locked
cargo bench -p tutor_core --bench adaptive_selection --locked
```

The native pipeline reports typical and complex parse, structural comparison,
typical and complex layout, and hit-test averages. It enforces the specified
2 ms typical parse, 8 ms typical layout, 30 ms complex layout, and 0.2 ms hit
test budgets. The content benchmark enforces the 500 ms full-curriculum load
and structural-validation budget. The selector benchmark performs 10,000
deterministic adaptive selections and uses a two-second regression ceiling.

Cold-start-to-window, steady UI frame time, input latency, resident memory, and
SQLite p95 write latency require a running graphical session and OS metrics.
They are recorded during the clean-machine release checklist against the
specification's 1.5 s target / 3 s hard start limit, 16.7 ms frame budget,
one-frame input budget, 150 MB memory target, and 20 ms p95 database budget.
The package scripts separately enforce the 60 MiB artifact target.

## Current local baseline

The complete harnesses were executed on the reference machine on 2026-08-07
against the current locked checkout:

| Probe | Observed |
|---|---:|
| Typical parse | 4.725 us |
| Complex parse | 12.680 us |
| Normalize and structural compare | 3.776 us |
| Typical RaTeX layout and mapping | 5.484 ms |
| Complex RaTeX layout and mapping | 13.876 ms |
| Hit test | 117 ns |
| Full curriculum load and structural validation | 14.564 ms |
| 10,000 adaptive selections | 86.757 ms |

These are a reproducible local baseline, not a claim about every supported
machine. A release record reruns the same commands after its final locked build
and reports any material regression.

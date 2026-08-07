# Release checklist

Automated CI establishes reproducibility, content/corpus completeness, native
runtime boundaries, license/advisory policy, cross-platform compilation and
tests, benchmark compilation, package construction, checksums, and each staged
binary's `--self-check`.

Before publishing a release candidate, a release operator must also record the
following product-level evidence for Linux, Windows, and every macOS platform
that will be advertised:

1. Start from a clean supported virtual machine with no TeX distribution,
   browser runtime add-on, or developer toolchain installed.
2. Disable network adapters or deny all process egress before installation.
3. Install the native package, launch the window, and complete one advanced
   built-in Learning lesson using pointer hints and keyboard-only traversal.
4. Close and reopen the application, then confirm the attempt, lesson progress,
   and affected skill mastery persisted.
5. Export, reset with explicit confirmation, and import the profile; compare
   the documented progress summary before and after.
6. Confirm the application neither attempted a connection nor launched a child
   process during the run.
7. Run the release benchmarks on the documented reference machine and attach
   their output to the release record.
8. Verify every published artifact against `SHA256SUMS`, sign/notarize where
   credentials are available, and record any platform intentionally omitted.

An automated package job is necessary evidence, but it is not represented as a
substitute for this clean-machine, network-disabled product acceptance test.

# Testing YARP

This document implements the test policy in [`TESTING_PLAN.md`](../TESTING_PLAN.md)
under the safety and review rules in [`CODING_RULES.md`](../CODING_RULES.md).
Behavioral expectations come from [`behavior-spec.md`](behavior-spec.md).

## Test requirements

- **`YARP-TEST-001` — Traceability.** Every behavior requirement maps to at
  least one deterministic test. Every fixed defect has a named regression, and
  every test fixture follows [`fixture-provenance.md`](fixture-provenance.md).
- **`YARP-TEST-002` — Independent expectations.** Scientific expected values
  are manually derived, invariant-based, or produced by a pinned independent
  oracle. Tests never call production code to calculate their own expectations.
- **`YARP-TEST-003` — Red-green correction.** Preserve accepted behavior with
  black-box tests before refactoring. For a known defect, first demonstrate a
  failing specification/regression test, then make the smallest correction and
  merge only with the full required suite green. Incorrect behavior is not a
  desired golden.
- **`YARP-TEST-004` — Test seams.** Core processing accepts injectable readers,
  writers, diagnostics, candidates, and deterministic randomness. In-memory
  and injected-failure tests cover errors without requiring process exits.
- **`YARP-TEST-005` — Deterministic assertions.** Exact goldens are limited to
  stable FASTA, stable diagnostics, and versioned seeded output. Temporary
  paths, platform error wording, and durations are checked structurally or
  normalized explicitly. Goldens are never rewritten automatically in CI.
- **`YARP-TEST-006` — Fast gate.** Formatting, pedantic Clippy with warnings
  denied, unit/integration/regression/property/doctests, documentation, the
  lockfile, and Linux smoke tests are required on pull requests. The fast CI job
  has a ten-minute job timeout, and spawned CLI smoke processes have a 30-second
  kill-and-reap deadline. Tests are not retried to conceal flakes.
- **`YARP-TEST-007` — Extended assurance.** Cross-platform/MSRV seeded goldens,
  differential digestion, fuzzing, Miri, coverage, mutation testing,
  dependency/license audit, benchmarks, and peak-memory measurements run in
  the appropriate matrix or scheduled tier.
- **`YARP-TEST-008` — Release artifacts.** Release qualification exercises staged
  native binaries and the non-root Docker image, verifies version/checksum
  agreement, and archives scientific, reproducibility, dependency, and
  benchmark reports. The downstream search-workflow smoke test remains
  conditional and MUST NOT be a release gate until that pinned workflow and
  its acceptance criteria are implemented.
- **`YARP-TEST-009` — Documentation and packaging.** Runnable README commands,
  help text, package metadata, container invocation, and version reporting are
  executable smoke tests.

## Local commands

Run the fast required checks from the repository root:

```text
cargo fmt --all -- --check
cargo clippy --locked --all-targets --all-features -- -D warnings -W clippy::pedantic
cargo test --locked --all-targets
RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps
```

When their pinned tools are installed, run the extended checks relevant to a
change:

```text
cargo llvm-cov --locked --all-targets --all-features --fail-under-lines 90 --fail-under-regions 90
cargo +nightly-2026-07-15 miri test --locked --lib
cargo bench --locked
cargo +nightly-2026-07-15 fuzz run fasta_parser
cargo +nightly-2026-07-15 fuzz run tryptic_digest
cargo +nightly-2026-07-15 fuzz run decoy_generation
cargo +nightly-2026-07-15 fuzz run fragment_scoring
cargo mutants --locked
cargo audit
cargo deny --locked --all-features check licenses bans sources
```

CI installs exact versions of `cargo-llvm-cov`, `cargo-fuzz`, `cargo-mutants`,
`cargo-audit`, and `cargo-deny`; the version declarations live in
`.github/workflows/scheduled.yml`. Use those same versions when reproducing a
scheduled result locally.

Fuzzing, benchmarking, Miri, coverage, and mutation commands are phase-specific;
their absence before the corresponding scaffold is implemented is reported,
not silently treated as a pass.

## Test placement and review

Private algorithm tests live beside their modules. `tests/` contains public API
and binary behavior, named regressions, reproducibility goldens, I/O failures,
and differential fixtures. Benchmarks live in `benches/`, and fuzz targets and
seed corpora live in the standalone `fuzz/` package.

A scientific-output golden update includes a readable diff, requirement IDs,
reason, seed and parameters, algorithm/scoring versions, dependency-lock change,
and scientific reviewer. Stable diagnostics may be exact; environment-specific
diagnostics use field assertions. See [`fixture-provenance.md`](fixture-provenance.md).

## CI tiers

| Tier | Required scope |
| --- | --- |
| Pull request | `YARP-TEST-006`, Linux CLI smoke tests, no hidden retries |
| Cross-platform | Linux/macOS/Windows, MSRV and pinned toolchain, exact seeded goldens, path and line-ending cases |
| Scheduled | Expanded properties, OpenMS differential checks, fuzz, Miri, coverage, mutation, dependency audit, benchmarks, memory |
| Release | All implemented scheduled gates, staged native/container artifacts, representative quality report; downstream search only after implementation |

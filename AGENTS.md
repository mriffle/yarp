# Repository Guidelines

## Project Structure & Module Organization

YARP is a Rust CLI for proteomics target-decoy FASTA generation. Source lives
in `src/`: `main.rs` coordinates execution; `config.rs` defines the CLI; the
remaining modules implement I/O, digestion, decoy generation, and logging. CI
lives in `.github/workflows/`; container packaging uses `Dockerfile`.

Read `CODING_RULES.md` before changing code. `AUDIT.md` records known defects;
`TESTING_PLAN.md` defines test architecture. Keep unit tests beside modules;
place integration tests, benchmarks, and fuzz targets in `tests/`, `benches/`,
and `fuzz/`.

## Engineering Priorities: Correctness & Speed

Scientific correctness and performance are the governing priorities. Output
must satisfy biological invariants and fail explicitly when it cannot. YARP
must remain fast on proteome-scale databases: prefer linear
algorithms, streaming I/O, bounded memory, and allocation-conscious hot paths.
Never trade correctness for speed. Prove correctness with independent expected
results and prove performance with reproducible benchmarks and scaling tests.

## Build, Test, and Development Commands

- `cargo build --locked`: build with the committed dependency graph.
- `cargo run --locked -- --fasta-file input.fasta > output.fasta`: run locally.
- `cargo test --locked --all-targets`: run unit and integration tests.
- `cargo fmt --all -- --check`: verify standard Rust formatting.
- `cargo clippy --all-targets --all-features -- -D warnings -W clippy::pedantic`:
  enforce repository lint policy.
- `cargo doc --no-deps`: verify public API documentation.

Keep stdout FASTA-only; diagnostics belong on stderr or an explicit log sink.

## Coding Style & Naming Conventions

Use `rustfmt` defaults. Follow Rust naming conventions: `snake_case` functions
and modules, `CamelCase` types and traits, and `SCREAMING_SNAKE_CASE` constants.
Safe, panic-free Rust is required; do not add `unsafe`, bare `unwrap`, or hidden
fallbacks for invalid biological data. Prefer borrowed inputs, minimal APIs,
typed contextual errors, deterministic algorithms, and benchmarked optimization.

## Testing Guidelines

Every bug fix needs a regression test that fails before the fix. Scientific
changes require manual examples, invariant/property tests, and reviewed golden
output when sequences change. Cover normal, boundary, malformed-input, and I/O
failure cases. Never generate expected results with the implementation under
test. Follow the coverage, fuzzing, Miri, benchmark, and differential-validation
requirements in `TESTING_PLAN.md`.

## Commit & Pull Request Guidelines

History favors short imperative messages such as `fix documentation`. Keep
commits focused. Pull
requests must explain the behavior change, reference audit/requirement IDs,
list verification commands, and disclose output, performance, dependency, or
compatibility changes. Include reviewed fixture or metric diffs for scientific
output changes. Do not mix unrelated cleanup with algorithm corrections.

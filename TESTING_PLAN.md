# YARP Testing and Rust Engineering Implementation Plan

## Status and intent

This document is the normative testing and Rust engineering plan for YARP. It
applies to the testing work described here and to production code added or
changed afterward.

Implementation status is tracked by requirement and audit finding in
`docs/audit-traceability.md`. A phase is complete only when its listed
verification is green; scaffold files alone do not establish completion.

## Current implementation status

The code, fast test suite, independent Python oracle, OpenMS comparison hook,
scientific-quality report, benchmarks, peak-memory measurement, four fuzz
targets, Miri/coverage/mutation/dependency jobs, cross-platform CI, and gated
binary/container release workflows are implemented. The local Rust 1.79
verification passes 90% overall line and region coverage gates.

The following are deliberately still qualification gates rather than claims
made by automation:

- fixture manifest entries remain `unreviewed` until a human scientific
  reviewer signs them;
- the 95% module-level coverage goals remain gap-finding targets (the enforced
  overall result is currently 92.53% lines and 90.10% regions); defensive
  overflow paths are not excluded or papered over with weak assertions;
- the pinned OpenMS and container smokes must run on a Docker-capable runner;
- quality thresholds and enforceable performance/memory baselines require
  repeated stable-runner evidence and maintainer approval;
- cross-platform, scheduled mutation, and full-duration fuzz results become
  evidence only after their workflows complete; and
- the downstream search-workflow smoke remains conditional until a workflow,
  fixture, and acceptance criteria are approved.

YARP generates decoys used in proteomics target-decoy workflows. A plausible
but incorrect output is more dangerous than an obvious crash because it can
silently influence peptide identification and false-discovery-rate estimates.
The primary engineering objective is therefore scientific correctness,
followed by reproducibility, explicit failure, maintainability, and measured
performance.

The plan deliberately uses the parts of the Rust development checklist that
fit this project. YARP is currently a synchronous, single-process command-line
program with no FFI, networking, embedded target, WebAssembly target, custom
macros, or concurrent execution. Those techniques will not be introduced
speculatively.

## Governing principles

### 1. Scientific behavior is specified before it is optimized

- Every biologically meaningful behavior must have a written requirement and
  at least one deterministic test.
- Expected results must come from manual derivation, a documented independent
  implementation, or a reviewed scientific invariant. Tests must not generate
  their expectations by calling the code under test.
- Known incorrect behavior must not be frozen as the desired result merely to
  make a characterization suite green.
- Performance work begins with a benchmark and ends with the full correctness
  suite. A faster result is unacceptable if it changes an unapproved
  biological outcome.
- Statistical properties of a decoy database are part of release validation;
  they cannot be replaced by line coverage.

### 2. Safe, panic-free Rust is the default

- Add `#![forbid(unsafe_code)]` to both the library and binary crates. YARP has
  no current need for unsafe Rust.
- User-controlled data, filesystem behavior, and ordinary runtime conditions
  must return typed errors rather than panic.
- Production code must not use bare `unwrap`, `expect`, `panic!`, `todo!`, or
  `unimplemented!` on reachable runtime paths.
- Tests may use `expect` only when its message explains which test setup
  invariant failed. Bare `unwrap` remains discouraged in tests because it
  produces poor diagnostics.
- If unsafe code is ever proposed, it requires a separate design review. It
  must be confined to the smallest core abstraction, document every safety
  invariant, include focused tests and Miri coverage, and demonstrate a
  measured need that safe Rust cannot reasonably meet.
- The current design has no data races because it has no shared concurrent
  state. Any future concurrency proposal must add determinism, race, ordering,
  and thread-count-invariance tests before it is accepted.

### 3. Ownership and APIs are designed for clarity and efficiency

- Prefer borrowed `&str`, slices, and generic `Read`/`BufRead`/`Write`
  interfaces when ownership is unnecessary.
- Own data at explicit boundaries: parsed configuration, the current FASTA
  record, cache entries that must outlive a call, and returned results.
- Avoid clones introduced only to satisfy an unclear ownership design. A clone
  that remains should have an obvious lifetime or performance rationale.
- Use `Cow` only when measurements show a real mix of borrowed and transformed
  data. Do not introduce it as decoration.
- Do not introduce `Rc`, `Arc`, interior mutability, `Pin`, `PhantomData`,
  custom `Drop`, arenas, pools, or custom allocators unless a concrete design
  requirement demands them.
- Prefer simple enum dispatch for the small, closed set of proteases and decoy
  methods. Use traits and associated types when they remove genuine coupling or
  enable independent implementations, not to create an abstract framework in
  advance.
- Public APIs must be minimal. Functions must not be made public solely so an
  integration test can reach an implementation detail; private behavior should
  be covered by module unit tests.

### 4. Errors preserve context

- Library operations return domain-specific error types, preferably derived
  with `thiserror` if the supported Rust version permits the selected release.
- Errors distinguish configuration, malformed FASTA, invalid sequence,
  unsupported residue, generation, input I/O, output I/O, and logging failures
  where callers can respond differently.
- Use `Result` and `?` for propagation while preserving the record identifier,
  line number, path, peptide, or residue position needed to diagnose failure.
- `anyhow` may be used only at the application boundary if it materially
  improves contextual reporting. Domain library APIs must retain typed errors.
- Recovery must be explicit. YARP must not silently substitute mass zero,
  silently ignore malformed records, or silently emit a target-identical decoy
  unless the documented policy explicitly permits and reports it.

### 5. Documentation is executable

- Enable missing-documentation checking for the public library API.
- Every public type and function documents inputs, outputs, errors, invariants,
  determinism, and relevant biological semantics.
- Public APIs include concise examples that compile as doctests.
- README commands are covered by smoke tests so documentation cannot drift from
  the binary.
- Compile-fail doctests are added only if type-level contracts are introduced.
  YARP should not add typestate or advanced generic machinery merely to create
  compile-fail examples.
- Fixture provenance and every independently generated expected result are
  documented.

### 6. Clippy and formatting are gates

- All code passes `cargo fmt --all -- --check`.
- All targets pass Clippy with warnings denied and `clippy::pedantic` enabled.
- Pedantic exceptions must be narrow, local, and accompanied by a comment that
  explains why the lint is inappropriate in that location.
- Repository-wide blanket `allow` attributes are not acceptable.
- Additional production lints should reject unsafe code and discourage panic,
  unwrap, expect, lossy casts, and ignored `Result` values. Exact lint names
  will be pinned to the supported compiler so CI remains reproducible.

### 7. Performance is allocation-conscious and benchmark-driven

- Prefer linear passes, cache-efficient data structures, and reuse of stable
  lookup data.
- Avoid per-residue and per-candidate allocation when a simpler borrowed or
  reusable representation is demonstrably clearer and faster.
- “Zero allocation,” SIMD, const generics, link-time optimization, PGO, memory
  layout control, and assembly inspection are tools, not goals. They are used
  only after profiling identifies a relevant bottleneck.
- Optimizations must include before-and-after benchmarks, memory measurements,
  and unchanged scientific test results.
- Peak memory is a first-class metric because the shuffle peptide cache grows
  with the number of unique peptides.

### 8. Builds and dependencies are reproducible

- `Cargo.lock` remains committed.
- Add a pinned `rust-toolchain.toml` and declare `rust-version` in
  `Cargo.toml`.
- Test, benchmark, fuzz, and audit tool versions are pinned in CI.
- Fixture inputs have checksums. Tests never download mutable reference data at
  runtime.
- Dependency changes run the entire deterministic, cross-platform, scientific,
  and security suite.
- Unused dependencies are removed.
- Release builds and the Docker build use an intentionally selected, compatible
  Rust version.

### 9. Techniques currently out of scope

The following checklist areas do not solve a present YARP requirement and must
not be introduced without a separate proposal:

- Async runtimes, futures, streams, cancellation, or executor selection.
- Network protocol code.
- Lock-free structures, actors, work stealing, atomics, or thread pools.
- FFI, C headers, bindgen, callbacks, or ABI stability.
- Embedded, `no_std`, device drivers, DMA, interrupts, or real-time behavior.
- WebAssembly or JavaScript interop.
- Declarative or procedural macro development.
- Custom dynamically sized types, GAT-heavy designs, trait aliases, and type
  state machinery unless they enforce a concrete YARP invariant more simply
  than ordinary types.
- Custom allocators, manual memory pools, SIMD intrinsics, PGO, or assembly
  tuning before profiling establishes a need.

## Required behavior specification

Before tests encode disputed behavior, create `docs/behavior-spec.md` with
stable requirement identifiers. At minimum it must decide the following.

### FASTA and sequence contract

- Accepted amino-acid alphabet: canonical residues, U/O, ambiguity codes
  B/J/X/Z, lowercase input, and any normalization.
- Treatment of terminal `*`, multiple terminal `*`, and internal `*`.
- Treatment of empty files, empty headers, empty sequences, duplicate headers,
  and sequence text before the first header.
- Treatment of blank lines, comment lines, internal whitespace, CRLF, invalid
  UTF-8, and extremely long lines.
- Behavior for input containing an existing decoy prefix.
- Whether target sequence wrapping and terminal-stop normalization are part of
  the public contract.

### Protease contract

- Exact trypsin rule, including cleavage after K/R and the proline exception.
- Whether digestion represents zero missed cleavages only.
- Whether decoy redigestion must retain the target's cleavage boundaries.
- What “terminal residue fixed” means for the first, internal, and final
  peptide.
- How internal KP/RP motifs are protected during rearrangement.

The recommended invariant is:

> Digesting a generated decoy with the selected enzyme produces segment
> boundaries equivalent to those used to generate it, while each corresponding
> segment retains the target segment's length and amino-acid multiset.

### Decoy identity and collision contract

- A decoy must differ from its target whenever a valid distinct rearrangement
  exists under the enzyme constraints.
- Unavoidable identity for short, palindromic, or low-complexity peptides must
  be counted and reported.
- Define whether collisions are evaluated per protein, per zero-missed-cleavage
  peptide, against the entire target peptide set, and/or against other decoys.
- `num_shuffles=0` should be rejected rather than interpreted as “emit the
  target.”
- Define retry and exhaustion behavior.

### Shuffle scoring contract

- Define b and y ions separately, charge assumptions, included cleavage
  positions, mass type, rounding or tolerance, and whether duplicate masses
  count once or by ion occurrence.
- Define handling of isobaric residues and supported noncanonical residues.
- Define tie behavior and valid early-stop lower bounds.
- Define whether a larger candidate set is guaranteed never to produce a worse
  score.

### Reproducibility contract

- Same sequence, method, and seed should produce the same decoy independently
  of FASTA record ordering and duplicate occurrence count.
- Exact seeded output should match across Linux, macOS, and Windows.
- Changes caused by RNG dependency upgrades require an explicit golden-output
  review and release note.
- Name the RNG, stable peptide-local seed derivation, byte encoding, shuffle
  procedure, candidate order, and tie behavior. Cross-platform goldens detect
  drift but do not substitute for this versioned contract.

### I/O and diagnostics contract

- Define stdout as FASTA-only output.
- Define stderr diagnostics and exit codes.
- Decide whether a log file beside the input is required, optional, or replaced
  by an explicit log path.
- Define behavior for broken pipes, failing readers/writers, read-only input
  directories, and partial output.

## Toolchain and dependency gate

The first implementation task is to choose and document the minimum supported
Rust version (MSRV). The current Dockerfile uses Rust 1.79, while current test
tool releases may require newer compilers. Do not let a development dependency
raise the project requirement accidentally.

The decision is one of:

1. Preserve Rust 1.79 and select compatible test-tool versions or standard
   library test helpers.
2. Intentionally raise the MSRV, update the Docker builder and CI together, and
   document the compatibility change.

After that decision:

- Add `rust-toolchain.toml`.
- Add `rust-version` to `Cargo.toml`.
- Pin development dependencies through `Cargo.lock`.
- Add documented commands for format, lint, test, documentation, coverage,
  Miri, benchmark, fuzz, mutation, and audit workflows.

Likely tools, subject to the MSRV decision:

- Rust's built-in unit, integration, and documentation test harness.
- `assert_cmd` or `std::process::Command` for binary tests.
- `tempfile` or `assert_fs` for isolated filesystem tests.
- `proptest` for property-based testing and minimized counterexamples.
- Criterion for statistical microbenchmarks.
- `cargo-fuzz` for coverage-guided fuzzing.
- `cargo-llvm-cov` for line and region coverage.
- `cargo-mutants` for mutation testing.
- `cargo-audit` and/or `cargo-deny` for dependency and license policy.

Because YARP is small, start with `cargo test`. Do not add a more complex test
runner until test volume or CI timing demonstrates a need.

## Target test architecture

```text
src/
  lib.rs                     # Minimal public, testable core
  main.rs                    # Thin CLI adapter
  config.rs
  fasta_processing.rs
  protease.rs
  decoy_generation.rs
  fragment_masses.rs         # If scoring is separated during refactoring

tests/
  integration.rs             # One integration crate with case modules
  cases/
    mod.rs
    cli.rs
    fasta.rs
    reverse.rs
    shuffle.rs
    error_handling.rs
    reproducibility.rs
    regressions.rs
    differential.rs
  common/
    mod.rs
    fasta_assertions.rs
    fixtures.rs
    failing_reader.rs
    failing_writer.rs
  fixtures/
    synthetic/
    golden/
    malformed/
    reference/
    fixture-manifest.toml

benches/
  digestion.rs
  rearrangement.rs
  fragment_scoring.rs
  full_pipeline.rs

fuzz/
  Cargo.toml
  fuzz_targets/
    fasta_parser.rs
    tryptic_digest.rs
    decoy_generation.rs
    fragment_scoring.rs
  corpus/

docs/
  behavior-spec.md
  testing.md
  fixture-provenance.md
  performance-baselines.md
```

Unit tests for private algorithms stay in `#[cfg(test)]` modules beside their
source. Integration tests exercise the public library API and compiled binary.
A single integration test crate with submodules avoids unnecessary repeated
compilation while retaining logical organization.

## Phased implementation plan

Each phase should be a reviewable change with a green required test suite. The
phases deliberately separate test infrastructure from biological corrections.

### Phase 0: Toolchain, policy, and behavior specification

Deliverables:

- Pin the Rust toolchain and declare the MSRV.
- Add `docs/behavior-spec.md` with requirement identifiers.
- Add `docs/testing.md` with local commands and CI tiers.
- Add lint policy for safe Rust, pedantic Clippy, missing public docs, and
  panic-free production code.
- Decide the invalid-residue, malformed-FASTA, decoy-collision, proline, scoring,
  logging, and reproducibility contracts.
- Define fixture review and provenance rules.

Acceptance criteria:

- The existing program still builds unchanged.
- Every known issue has a desired requirement, even if the implementation does
  not yet satisfy it.
- No advanced Rust mechanism is introduced without a documented need.

### Phase 1: Black-box baseline scaffold

Add integration tests against the compiled current binary before refactoring
production code.

Required initial cases:

- `--help` and `--version`.
- No arguments and missing required arguments.
- Missing input path.
- One target with default reverse.
- Multiple records with multiline sequences.
- Explicit shuffle with a fixed seed and one attempt.
- Shuffle with a fixed seed and 20 attempts.
- Custom decoy prefix.
- Terminal `*` normalization.
- Exact target-then-decoy ordering.
- Exact stable stdout, exit status, and stable diagnostic fields. Normalize or
  structurally assert temporary paths, platform error text, and elapsed time.
- Output reparses as FASTA and has exactly twice the input record count.

Golden outputs in this phase characterize only behavior that the specification
has accepted. Known bugs are listed in the regression manifest but are not
asserted as desirable output.

Acceptance criteria:

- Production source is unchanged.
- Tests run in isolated temporary directories.
- Golden files are manually reviewed and include purpose metadata.
- No diagnostic text appears in FASTA stdout.

### Phase 2: Behavior-preserving test seams

Refactor under the Phase 1 black-box safety net:

- Add `src/lib.rs` and keep `main.rs` as a thin adapter.
- Accept generic `BufRead` and `Write` inputs for core processing.
- Separate FASTA parsing, normalization, generation, and serialization.
- Expose a minimal pure decoy-generation operation.
- Separate shuffle candidate generation from candidate selection.
- Separate fragment calculation from shuffle orchestration.
- Inject diagnostic output rather than requiring a concrete log `File`.
- Centralize enzyme cleavage and terminal-preservation rules.
- Add typed domain errors with contextual information.

Ownership requirements:

- Borrow sequence text while a transformation does not need ownership.
- Hold only one protein record during streaming operation.
- Own cache keys only when they must persist across records.
- Avoid a public API that exposes the chosen cache implementation.

Acceptance criteria:

- No intended output changes.
- All deterministic Phase 1 goldens remain byte-for-byte identical; normalized
  diagnostic assertions continue to match their documented fields.
- No unsafe code.
- Pedantic Clippy, formatting, and documentation checks pass.

### Phase 3: Unit and deterministic integration coverage

Implement the module test matrices below. Tests for already-correct behavior
land immediately. Tests for known incorrect behavior are added immediately
before the corresponding fix in a red-green change.

Acceptance criteria:

- Critical scientific functions have direct unit tests.
- Every public API has documentation and at least one doctest where an example
  is useful.
- All error branches that can be deterministically induced have tests.
- Tests are independent of execution order and the developer's current
  directory.

### Phase 4: Property and regression tests

- Add generated valid and invalid sequences with `proptest`.
- Persist minimized failing inputs.
- Implement all named known-issue regressions.
- Add database-level invariants and collision reporting checks.
- Add cross-platform seeded reproducibility goldens.

Acceptance criteria:

- Generated cases never panic or hang.
- Every fixed defect has a permanent, plainly named regression test.
- No known-failure test remains indefinitely ignored.
- Every high-severity audit finding is fixed or explicitly rejected by a
  documented scientific decision before Phase 5 begins.
- `docs/audit-traceability.md` links every `AUD-*` finding to its requirement,
  test or measurement, disposition, and closure evidence.

### Phase 5: Independent scientific validation

- Create manually reviewed digestion fixtures.
- Generate a second reference set using a pinned independent implementation,
  initially OpenMS ProteaseDigestion configured identically to YARP.
- Compare peptide sequences and coordinates.
- Add representative proteome quality metrics.
- Record tool versions, commands, input checksums, and reviewer decisions.

Acceptance criteria:

- YARP digestion agrees with the approved independent oracle for all reference
  fixtures.
- Any intentional disagreement is documented as a specification decision and
  has a focused test.
- Release-quality metric thresholds are reviewed rather than inferred from the
  current implementation.

### Phase 6: Performance, memory, and fuzzing

- Establish Criterion benchmarks and an informational current baseline.
- Add scaling series that expose algorithmic complexity.
- Add peak-memory and cache-growth measurements.
- Add four fuzz targets and seed corpora.
- Convert every meaningful fuzz failure into a deterministic regression.

Acceptance criteria:

- Performance thresholds are set only after repeatable measurements.
- Corrected digestion demonstrates approximately linear scaling.
- Peak memory for representative inputs is recorded and bounded by an approved
  expectation.
- Scheduled fuzz jobs complete without untriaged crashes, hangs, or excessive
  allocations.

### Phase 7: CI and release qualification

- Replace obsolete CI action patterns as needed.
- Add fast pull-request, cross-platform, nightly, and release tiers.
- Test packaged binaries and the Docker image, not only `cargo run`.
- Archive coverage, mutation, benchmark, differential, and scientific-quality
  reports.

Acceptance criteria:

- Required checks pass on every supported platform and the declared MSRV.
- Release artifacts reproduce the tested behavior.
- A release cannot be published without the scientific validation report.

## Detailed test matrix

### Configuration and CLI unit tests

Test:

- All documented defaults.
- Every valid decoy method and protease value.
- Missing input argument.
- Existing regular file, missing path, directory path, and unreadable input.
- Empty decoy prefix and prefixes containing whitespace or `>` according to the
  specification.
- Seed zero and `u64::MAX`.
- Shuffle counts zero, one, typical values, very large values, negative text,
  and nonnumeric text.
- Shuffle-only options supplied with reverse mode.
- Help and version exit successfully.
- Invalid CLI input returns the documented nonzero exit code.
- Reported version derives from Cargo package metadata rather than duplicated
  constants.

### FASTA parsing and normalization unit tests

Normal cases:

- One record and many records.
- Single-line and multiline sequences.
- Blank lines according to policy.
- LF and CRLF.
- Final record with and without a terminal newline.
- UniProt-style pipe-delimited headers and descriptions with spaces.
- Paths and headers containing Unicode.
- Long headers, long lines, and lines at buffer boundaries.
- One and multiple terminal `*` characters.

Malformed and policy cases:

- Empty file.
- Sequence text before the first header.
- Sequence-only file.
- Bare `>` header.
- Empty sequence.
- Consecutive headers.
- Leading whitespace before `>`.
- Internal whitespace.
- Internal `*`.
- Lowercase input.
- Each of B, J, X, Z, U, and O.
- Digits and punctuation.
- Invalid UTF-8.
- Duplicate headers.
- Already-prefixed decoy headers.
- Comment lines beginning with `;`.

I/O behavior:

- Reader failure before the first record and midway through a record.
- Writer failure during a header, target sequence, decoy header, and decoy
  sequence.
- Flush failure.
- Diagnostic writer failure.
- Broken pipe.
- Read-only input directory.
- Partial output behavior follows the documented contract.

### Trypsin digestion unit tests

Use independently enumerated peptide sequences and coordinates for:

- Empty sequence.
- No K or R.
- Terminal K and terminal R.
- K or R at the first position.
- Multiple cleavage sites.
- Consecutive K/R residues.
- KP and RP exceptions.
- Multiple protected KP/RP sites in one peptide.
- N-terminal P and C-terminal P.
- K/R followed by every accepted amino acid.
- Ambiguous and lowercase residues according to policy.
- A long protein with no cleavage sites.
- A long protein with dense cleavage sites.

Add an exhaustive neighbor table over every accepted `(current, next)` residue
pair. Cleavage must occur if and only if the selected protease rule permits it.

### Pseudo-reverse unit tests

Examples:

- Empty, one-residue, and two-residue peptides.
- Odd and even lengths.
- Terminal K, terminal R, and a nontryptic protein terminus.
- Repeated residues and palindromes.
- Internal KP/RP motifs.
- Multiple digest segments.
- First and last protein segments.

Invariants:

- Length is unchanged.
- The exact residue multiset is unchanged.
- Precursor residue mass is unchanged.
- Required terminal residues are unchanged.
- Applying peptide pseudo-reverse twice returns the original peptide.
- Seed and RNG state have no effect.
- Redigestion preserves the specified cleavage boundaries.

### Shuffle unit tests

Examples and bounds:

- One, five, and 20 candidate attempts.
- Terminal K/R and nontryptic termini.
- Empty, one-residue, and two-residue peptides.
- Homopolymers and peptides with few unique permutations.
- Palindromes.
- Internal KP/RP motifs.
- A generated candidate identical to the target.
- No valid distinct constrained permutation.
- Score ties.
- Repeated peptide cache hits across and within proteins.
- A practical configured upper bound for candidate attempts.

Determinism:

- Same peptide, seed, method, and configuration gives the same result.
- Reordering FASTA records does not alter peptide mapping.
- Adding an unrelated earlier protein does not alter peptide mapping.
- Duplicate count does not alter mapping.
- Linux, macOS, and Windows produce identical seeded goldens.
- An intentional RNG dependency upgrade produces an explicit reviewed golden
  diff.

Candidate selection:

- Test selection with an injected, known candidate list rather than relying on
  random chance.
- Select the lowest-scoring candidate.
- Apply the documented tie rule.
- Adding candidates cannot worsen the selected score.
- Early stopping occurs only at a proven lower bound.
- Candidate exhaustion follows the collision policy.

### Fragment calculation and scoring unit tests

Test:

- Every supported residue mass.
- Several manually calculated short peptides.
- Prefix and suffix ion series separately.
- Exclusion of the full-length precursor where specified.
- Empty, one-residue, and two-residue peptides.
- L/I isobaricity.
- K/Q proximity under the selected tolerance.
- Repeated equal masses.
- U and O.
- Every accepted ambiguity code.
- Unsupported residues return the specified error.
- Values immediately below and above rounding or tolerance boundaries.
- Identical-peptide maximum similarity.
- Disjoint fragment sets.
- Score symmetry and numeric bounds where required.
- Cross-series coincidences do not count accidentally if series identity is
  part of the contract.

Include `GAK` as a lower-bound regression: nominal rounding can collapse the
body mass and terminal K mass into one unique value, invalidating an assumed
minimum of two shared set members.

### Serialization and database-level integration tests

- Exactly two output records per accepted target record.
- Target and decoy are adjacent if that remains the contract.
- Target header is preserved exactly.
- Decoy prefix is applied exactly once.
- Target normalization is documented and consistent.
- Every output record reparses.
- No stderr or log text appears in stdout.
- Every target/decoy protein pair has equal length and residue composition.
- Redigested target and decoy satisfy the approved boundary invariant.
- Target-decoy peptide collisions are counted and reported.
- Under a local/report-only collision policy, processing is streaming: a test
  reader demonstrates that the entire file need not be loaded before output
  begins. A future database-global prevention policy instead requires an
  explicit two-pass/index design and memory model.

### Error-path tests

- Every custom error variant has a construction path and display test.
- Error chains preserve source errors.
- Errors include paths, line numbers, record identifiers, residue positions, or
  peptide context where applicable.
- No malformed user input panics.
- Errors do not accidentally include full unrelated sequences or sensitive
  filesystem content.
- Partial-output semantics are explicit and tested.

### Documentation tests

- Public FASTA parsing example.
- Tryptic digestion example including a proline exception.
- Pseudo-reverse example.
- Deterministic shuffle example.
- Full in-memory target-decoy generation example using `Cursor` and `Vec<u8>`.
- Error-handling example.
- CLI examples are covered by smoke tests even when they are not Rust doctests.

## Property-based and metamorphic tests

Generate canonical and policy-approved noncanonical sequences with biased
distributions for K, R, P, repeated residues, short peptides, and cleavage
boundaries. Run a bounded case count on pull requests and a much larger count
nightly.

Required properties:

- Decoy length equals target length.
- Decoy residue counts exactly equal target residue counts.
- Precursor residue mass is conserved.
- Output contains only accepted residues.
- Redigestion satisfies the cleavage-boundary contract.
- Every output peptide satisfies the enzyme rule.
- Pseudo-reverse is an involution only if the approved constraint-correction
  algorithm formally preserves that property; biological boundary,
  composition, and terminal invariants take precedence.
- Shuffle is deterministic for a fixed seed and specification.
- Adding shuffle candidates cannot worsen the chosen score.
- Output record count is twice the accepted target count.
- Target headers are unchanged and decoy headers are prefixed exactly once.
- Diagnostics never enter stdout.
- No valid or invalid generated input panics or hangs.
- If a valid distinct constrained permutation exists, the collision policy is
  satisfied.

Persist minimized failures in the property regression corpus. Promote every
biologically meaningful minimized failure to a named deterministic regression
test with an explanatory comment.

## Named regression suite for known issues

| ID | Input or condition | Required behavior |
| --- | --- | --- |
| `REG-PROLINE-001` | `AKAAPK` | Rearrangement does not suppress the `AK | AAPK` target boundary. |
| `REG-PROLINE-002` | Internal KP/RP | Rearrangement does not create a new tryptic boundary. |
| `REG-PROLINE-003` | Next segment can start P after rearrangement | The preceding K/R remains cleavable. |
| `REG-SHUFFLE-000` | `--num-shuffles=0` | Configuration is rejected. |
| `REG-COLLISION-001` | Two-residue tryptic peptide | Identity is explicitly reported under the approved policy. |
| `REG-COLLISION-002` | Palindrome or homopolymer | Unavoidable identity is counted and reported. |
| `REG-COLLISION-003` | Random candidate equals target | Retry/exhaustion behavior follows the specification. |
| `REG-MASS-001` | B/J/X/Z or lowercase | Explicit residue policy; never silent mass zero. |
| `REG-MASS-002` | `GAK` | A rounded-mass collision does not make early stopping incorrect. |
| `REG-MASS-003` | Cross-series nominal mass match | Scoring follows the defined ion-series semantics. |
| `REG-FASTA-001` | Sequence before first header | Clean validation failure. |
| `REG-FASTA-002` | Empty record | Explicit documented result. |
| `REG-FASTA-003` | Invalid UTF-8 | Typed error without panic or partial silent success. |
| `REG-IO-001` | Read-only input directory | Core generation does not unexpectedly require adjacent write access. |
| `REG-IO-002` | Writer fails midway | Error and partial-output behavior are deterministic. |
| `REG-PERF-001` | 10x protein length | Digestion scaling remains approximately linear after correction. |
| `REG-MEMORY-001` | Many unique peptides | Cache memory behavior remains within the approved bound. |
| `REG-REPRO-001` | Reordered records | Peptide mapping remains identical. |
| `REG-REPRO-002` | Duplicate added or removed | Existing peptide mappings remain identical. |

Rust has no permanent expected-failure mechanism appropriate for these
scientific contracts. Implement each known issue using red-green development:
add the failing specification test, demonstrate the failure, implement the
smallest correction, and merge only when green. Do not retain ignored tests
without a linked, owned, time-bounded reason.

## Fixtures and independent oracles

### Synthetic fixtures

Use short, hand-designed proteins in which every residue has a purpose. The
fixture manifest records:

- Stable fixture ID.
- Requirement or regression IDs covered.
- Biological rationale.
- Expected peptides and coordinates.
- Expected normalization.
- Expected target-decoy properties.
- Human reviewer and review date.

### Curated reference fixtures

Commit a small, license-compatible, version-pinned subset of real protein
records with:

- Source database and release.
- Accession list.
- Retrieval date.
- License and attribution.
- Original file SHA-256.
- Any transformation performed before committing.
- Independent digestion tool, version, configuration, command, and output
  checksum.

Tests must not retrieve current UniProt or another mutable database during a
test run.

### Independent digestion validation

Use a pinned OpenMS ProteaseDigestion environment as the initial external
differential oracle. Configure enzyme, specificity, missed cleavages, and
length filters explicitly. Compare the duplicate-sensitive peptide sequence
multiset with OpenMS. Compare start/end coordinates with the separately
implemented, checked-in reference oracle because OpenMS `Digestor` FASTA output
does not retain unambiguous source coordinates. Keep small reviewed oracle
results in the repository and run the external differential comparison in
scheduled CI and release qualification.

An intentional disagreement with OpenMS is possible, but it must be resolved as
a documented YARP specification decision rather than hidden by changing a
fixture.

### Golden-output governance

- Exact goldens cover the CLI and a small number of deterministic algorithms.
- Invariant tests cover broad biological behavior without overfitting to one
  RNG implementation.
- Golden files are never regenerated automatically in CI.
- A golden update includes a human-readable diff, reason, seed, dependency
  versions, and scientific review when peptide sequences change.

## Statistical decoy-quality validation

For pinned representative proteomes and synthetic stress databases, calculate:

- Target and decoy protein counts.
- Target and decoy peptide counts under the configured digestion rule.
- Fraction of unchanged decoy proteins.
- Fraction of unchanged decoy peptides.
- Target-decoy peptide overlap.
- Decoy-decoy collisions.
- Number and reason for unavoidable collisions.
- Protein and peptide length distributions.
- Cleavage-site and missed-boundary distributions.
- Global and positional amino-acid composition.
- Shared-fragment-score distributions.
- Score improvement for 1, 5, and 20 shuffle attempts.
- Reproducibility hashes for every method and seed.

Thresholds must be approved from scientific expectations and independent
baselines, not copied from current output. Store reports as CI artifacts and
attach the approved report to releases.

A later release-qualification stage should pass a small generated database
through a pinned open-source proteomics search workflow. It should verify FASTA
consumption, accession parsing, decoy-prefix recognition, target/decoy counts,
and downstream usability. This supplements rather than replaces unit tests.
It is not a release gate until the workflow, pinned dependencies, and reviewed
acceptance thresholds are implemented.

## Smoke-test matrix

### Native binary

Run on Linux, macOS, and Windows:

- Debug and release build.
- Help and version.
- No arguments.
- README default reverse command.
- README seeded shuffle command.
- Input and output paths containing spaces.
- Unicode path where supported.
- LF and CRLF input.
- Stdout redirection.
- Missing, malformed, and unreadable input.
- Exit status and diagnostic stream checks.
- Output reparsing and target/decoy count verification.
- Exact seeded output equivalence across platforms.

### Docker image

- Build from a clean checkout and committed lockfile.
- Invoke the documented command.
- Run as a non-root UID/GID.
- Use a bind-mounted read-only input and a writable output location.
- Verify entrypoint behavior with no arguments and with `yarp` explicitly.
- Verify version metadata.
- Compare output with the native release binary.
- Reparse output and enforce a timeout.

### Release artifacts

- Test downloaded/package-staged binaries rather than `cargo run`.
- Verify SHA-256 files.
- Verify version agreement among binary, package metadata, image metadata, and
  release tag.
- Run the minimum end-to-end FASTA fixture on every artifact.

## Performance and memory plan

Correctness tests must not contain fragile wall-clock assertions. Performance
tests run in a distinct benchmark environment.

### Microbenchmarks

Benchmark:

- Tryptic digestion at 100, 1,000, 10,000, 100,000, and 1,000,000 residues.
- Low, typical, and high cleavage density.
- A long protein with no cleavage site.
- Pseudo-reverse by peptide and protein length.
- Shuffle with 1, 5, and 20 attempts.
- Fragment generation by peptide length.
- Candidate scoring with typical and collision-heavy fragment sets.
- Peptide-cache hit and miss.
- FASTA parsing independent of decoy generation.

Use deterministic generated inputs and `black_box` where appropriate. Include
throughput, time per residue or peptide, and allocation measurements where a
reliable tool is available.

### End-to-end benchmarks

Measure:

- Reverse and shuffle throughput in MB/s and proteins/s.
- Time to first output.
- Peak resident memory.
- Cache growth as unique-peptide count increases.
- One large protein versus many small proteins.
- Repeated-peptide versus unique-peptide databases.
- A pinned representative proteome.

### Regression policy

- Record the current O(n-squared) digestion behavior as an informational
  baseline; do not normalize it as acceptable.
- After the digestion implementation becomes linear, establish the first
  enforceable baseline.
- Pull-request benchmarks are informational unless run on a stable dedicated
  host.
- Nightly benchmarks on a stable host compare against a versioned baseline.
- Set failure thresholds after repeated measurements; a sustained 10-15%
  regression is a candidate starting policy, not an automatic scientific
  constant.
- Add a scaling-shape check so a 10x input increase cannot regress toward 100x
  digestion work.
- Memory limits account for input size and unique-peptide count.

No optimization is complete until formatting, pedantic Clippy, unit,
integration, property, regression, differential, and documentation tests still
pass.

## Fuzzing and robustness plan

Create coverage-guided fuzz targets for:

1. Raw bytes into the FASTA parser.
2. Arbitrary residue sequences into tryptic digestion.
3. Arbitrary valid configuration and sequences into decoy generation.
4. Arbitrary peptides into fragment calculation and scoring.

Bound generated sizes and shuffle counts so resource-exhaustion findings are
meaningful. Assert:

- No panic or abort.
- No integer underflow or overflow.
- No unbounded loop.
- No excessive allocation for bounded input.
- Typed, deterministic errors for rejected inputs.
- Successful output reparses.
- Successful decoys preserve length and composition.
- Deterministic output for a fixed structured input.

Run short fuzz jobs nightly and longer jobs before a release. Commit minimized
corpus cases. Any scientifically meaningful crash or discrepancy also becomes
a named deterministic regression test.

## Miri, memory safety, and concurrency policy

- Run `cargo +nightly miri test --lib` in scheduled CI for the Miri-compatible
  pure library suite.
- Expand Miri coverage to any new core abstraction that manipulates complex
  ownership or introduces unsafe code.
- Any test that cannot run under Miri must be listed with the unsupported
  operation; it must still run in the normal suite.
- Because YARP forbids unsafe code, Miri is defense in depth rather than a
  license to add unsafe optimization.
- Use long-running stress and peak-memory tests to distinguish bounded retained
  state from growth proportional to the full database.
- If concurrency is proposed later, require exact output independence from
  thread count and scheduling, race-detection appropriate to the implementation,
  and benchmarks demonstrating a meaningful gain.

## Coverage and mutation policy

Coverage is a gap-finding aid, not proof of correctness.

Initial goals:

- At least 90% overall line/region coverage.
- At least 95% for FASTA parsing, digestion, decoy generation, fragment scoring,
  and error handling.
- Every reachable error variant and branch has an intentional test.
- Exclusions are documented and reviewed.

Do not add weak assertions merely to raise coverage. Mutation testing is the
quality backstop. The suite should kill mutations that:

- Remove K or R cleavage.
- Remove or invert the proline exception.
- Skip the final peptide.
- Move a protected terminus.
- Change a residue mass.
- Alter a fragment boundary.
- Reverse score ordering.
- Bypass collision detection.
- Ignore a reader or writer error.
- Change record count or header prefix behavior.

Run targeted mutation tests on changed scientific modules in pull requests when
practical and a complete core mutation run on a schedule. Surviving mutations
are reviewed as missing tests, equivalent behavior, or explicitly excluded
unreachable code.

## CI tiers

### Every pull request

Target duration: under five minutes for the normal fast path.

- `cargo fmt --all -- --check`.
- Pedantic Clippy on all targets and features with warnings denied.
- Unit, integration, regression, property, and doctests.
- Linux CLI smoke tests.
- Documentation build with warnings denied.
- Lockfile consistency.
- A ten-minute fast-job timeout and 30-second kill-and-reap deadlines for
  spawned CLI smoke processes.
- No retries that conceal flaky tests.

### Cross-platform main/PR matrix

- Linux, macOS, and Windows.
- Declared MSRV and pinned current project toolchain.
- Debug and release where behavior can differ.
- Exact seeded-output comparison.
- Path, line-ending, and filesystem behavior.

### Nightly or scheduled

- Expanded property-test case count.
- Differential OpenMS validation.
- Fuzzing.
- Criterion benchmarks.
- Peak-memory measurement.
- Coverage report.
- Core mutation testing.
- Miri library tests.
- Dependency security and license audit.

### Release qualification

- All scheduled checks.
- Longer fuzzing duration.
- Representative-proteome quality metrics.
- Native packaged binaries on all supported platforms.
- Docker build and non-root smoke tests.
- Downstream search-workflow smoke test once its pinned workflow and acceptance
  criteria are implemented.
- Archived scientific validation, benchmark, dependency, and reproducibility
  reports.

## Review rules for all future coding

Every production change must answer:

1. Which behavior requirement does this implement or preserve?
2. What unit and integration tests prove it?
3. What malformed or boundary input was considered?
4. Can the operation fail, and is its error contextual and panic-free?
5. Is ownership clear, and are allocations/clones necessary?
6. Does it add public API surface, dependency weight, or advanced machinery?
7. Does it change deterministic output or scientific interpretation?
8. Does it need a benchmark, memory measurement, differential comparison, or
   new fixture?
9. Does it pass formatting, pedantic Clippy, documentation, tests, Miri where
   applicable, and security audit?
10. Does it remain reproducible and cross-platform?

Advanced patterns are acceptable only when the answer to question 6 includes a
specific requirement and evidence that the simpler safe design is inadequate.

## Definition of done for the testing program

The comprehensive testing scaffold is complete when:

- Every approved behavior requirement maps to one or more tests.
- Every known issue maps to a regression test, smoke test, measurement, or
  documented disposition appropriate to the finding.
- Critical algorithms have manual examples, generated invariants, and an
  independent comparison where available.
- Public APIs are documented and examples compile and run.
- Production code is safe and panic-free for user-controlled conditions.
- Formatting and pedantic Clippy pass without unexplained broad exceptions.
- Tests pass on all supported platforms and the declared MSRV.
- Seeded output is reproducible under the documented contract.
- Differential tryptic digestion agrees with the approved independent oracle.
- Malformed inputs return documented errors without panic.
- Coverage and mutation results demonstrate that tests assert behavior rather
  than merely execute code.
- Performance and peak-memory baselines are recorded and enforced on a stable
  runner.
- Fuzzing has no untriaged crashes, hangs, or resource failures.
- Miri passes the compatible library suite.
- Dependency audit passes and `Cargo.lock` is current.
- Golden changes require explicit review and provenance.
- Every release includes an archived scientific validation report.

## Reference documentation

- [Cargo tests](https://doc.rust-lang.org/cargo/guide/tests.html)
- [Cargo test command](https://doc.rust-lang.org/cargo/commands/cargo-test.html)
- [Proptest](https://docs.rs/proptest/)
- [Rust Fuzz Book](https://rust-fuzz.github.io/book/)
- [Criterion](https://docs.rs/criterion/)
- [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov)
- [cargo-mutants](https://github.com/sourcefrog/cargo-mutants)
- [Miri](https://github.com/rust-lang/miri)
- [OpenMS ProteaseDigestion](https://www.openms.org/doxygen/release/3.0.0/html/classOpenMS_1_1ProteaseDigestion.html)

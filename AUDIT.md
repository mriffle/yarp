# YARP Code Review Audit

## Audit metadata

- Project: YARP — Yet Another Rearranger of Peptides
- Audited revision: `v1.3.0`, commit `f06cbe2`
- Audit type: source, architecture, scientific-behavior, performance, packaging,
  and delivery review
- Source reviewed: all Rust source files, Cargo manifests and lockfile, README,
  Docker packaging, GitHub Actions workflows, and relevant repository history
- Rust source size at the audited revision: 377 lines

This audit describes the code as it exists at `v1.3.0`. The newly added
[`TESTING_PLAN.md`](TESTING_PLAN.md) is a proposed remediation plan and is not
evidence that the current implementation is tested.

The local audit environment did not contain `cargo` or `rustc`, so the existing
binary was not rebuilt or executed during the initial review. Confirmed
findings below are based on complete source tracing and, where applicable,
small examples that follow directly from the implemented algorithms. Dynamic
verification is part of the testing implementation plan.

## Executive assessment

YARP is a compact, readable Rust command-line utility that reads a protein
FASTA, emits each normalized target, digests the target with trypsin, rearranges
the resulting peptides, and emits a paired decoy. It supports pseudo-reverse
and seeded pseudo-shuffle generation.

The small codebase and limited dependency surface are strengths, but the
current assurance level is not adequate for a bioinformatics tool whose output
can influence target-decoy false-discovery-rate workflows. The most important
problems are:

1. Rearrangement can destroy or create tryptic cleavage sites around proline.
2. Target-identical decoys and target/decoy peptide collisions are not rejected
   or reported.
3. Shuffle selection uses an approximate and incompletely specified fragment
   similarity measure.
4. Unsupported residues silently contribute zero mass during shuffle scoring.
5. Malformed FASTA and invalid sequences can be accepted without a clear error.
6. There are no unit, integration, regression, property, or scientific
   validation tests.

These are primarily scientific correctness and data-integrity risks, not Rust
memory-safety risks. The audited source contains no unsafe Rust.

## Severity definitions

- **High:** Can silently change scientific interpretation, emit biologically
  invalid or misleading output, or leave core correctness without meaningful
  verification.
- **Medium:** Can materially affect reproducibility, performance, memory use,
  reliability, extensibility, or operational behavior.
- **Low:** Maintainability, packaging, documentation, or efficiency issue with
  limited direct effect on scientific output.

## Findings summary

| ID | Severity | Area | Finding |
| --- | --- | --- | --- |
| `AUD-001` | High | Scientific correctness | Rearrangement does not reliably preserve tryptic boundaries around proline. |
| `AUD-002` | High | Scientific correctness | Target-identical decoys and peptide collisions are allowed silently. |
| `AUD-003` | High | Shuffle scoring | Fragment similarity is an approximate nominal-mass set intersection. |
| `AUD-004` | High | Sequence validity | Unknown residues are assigned mass zero during shuffle scoring. |
| `AUD-005` | High | Input integrity | FASTA structure and sequence contents are not validated. |
| `AUD-006` | High | Assurance | The project has no substantive automated tests or scientific oracle. |
| `AUD-007` | Medium | Shuffle correctness | The hard-coded minimum similarity score of two is not universally valid. |
| `AUD-008` | Medium | Performance | Trypsin digestion is quadratic in protein length. |
| `AUD-009` | Medium | Memory | The shuffle peptide cache grows without a bound. |
| `AUD-010` | Medium | Reproducibility | Shuffle results depend on database order and preceding unique peptides. |
| `AUD-011` | Medium | Data integrity | YARP silently rewrites target records and removes trailing stop markers. |
| `AUD-012` | Medium | Operations | A writable log beside the input FASTA is mandatory. |
| `AUD-013` | Medium | Reliability | Streaming failures can leave a plausible-looking partial output database. |
| `AUD-014` | Medium | Architecture | Protease behavior is split from hard-coded K/R rearrangement logic. |
| `AUD-015` | Medium | Architecture | Hard-coded process I/O and a binary-only design impede direct testing. |
| `AUD-016` | Medium | Tooling | CI performs a nominal test command but lacks tests and quality gates. |
| `AUD-017` | Medium | Configuration | Configuration validation is incomplete and partly process-exiting. |
| `AUD-018` | Medium | Release engineering | Version values and release behavior can drift across files and artifacts. |
| `AUD-019` | Low | Efficiency | Shuffle scoring repeatedly allocates lookup maps and temporary sets. |
| `AUD-020` | Low | Efficiency | Standard output is not explicitly locked and buffered for the run. |
| `AUD-021` | Low | Maintainability | Logging contains dead coupling and an unused dependency. |
| `AUD-022` | Low | Containers | The container entrypoint does not invoke YARP by default. |
| `AUD-023` | Low | Documentation | README descriptions and examples contain inaccuracies. |
| `AUD-024` | Low | Packaging | Cargo package metadata is incomplete. |

## Detailed findings

### AUD-001: Rearrangement does not reliably preserve tryptic boundaries around proline

**Severity:** High
**Status:** Confirmed from source and a minimal sequence example

#### Evidence

Trypsin digestion cleaves after K/R only when the next target residue is not P
in [`src/protease.rs`](src/protease.rs#L15). Reverse and shuffle then preserve
only a peptide's final K/R in
[`src/decoy_generation.rs`](src/decoy_generation.rs#L37) and
[`src/decoy_generation.rs`](src/decoy_generation.rs#L104). They do not preserve
the context on either side of every K/R after peptides are concatenated.

Minimal reverse example:

```text
Target protein:  AKAAPK
Target digest:   AK | AAPK
Reversed pieces: AK | PAAK
Decoy protein:   AKPAAK
Decoy digest:    AKPAAK
```

The target K at the first boundary is followed by A and is cleaved. In the
decoy it is followed by P, so the boundary is suppressed. The inverse problem
also occurs: an internal target KP/RP pair that prevented cleavage can be
separated by reversal or shuffling, creating a new cleavage site.

#### Why this is a problem

The documented strategy is peptide-aware rearrangement with protease termini
preserved. A decoy that digests into a different segmentation changes peptide
counts, peptide-length distributions, cleavage context, and the search space
seen by downstream proteomics software. That can make the decoy population a
poorer model of incorrect target matches.

#### Proposed remediation

1. Define a formal enzyme-boundary invariant in `docs/behavior-spec.md`.
2. Centralize cleavage semantics in one protease rule abstraction.
3. Make rearrangement constraint-aware:
   - Preserve every protected internal KP/RP relationship, or otherwise ensure
     every internal K/R remains followed by P.
   - Prevent a rearranged downstream segment from starting with P when that
     would suppress the preceding cleavage.
4. Redigest every candidate and compare its boundary coordinates or segment
   lengths to the target digest before accepting it.
5. If no nonidentical candidate satisfies the constraints, report an
   unavoidable collision instead of silently changing digestion behavior.
6. Decide and document how pseudo-reverse should behave when a literal reverse
   violates the constraints: deterministic constrained correction, explicit
   fallback, or reported inability to produce a valid decoy.

#### Closure evidence

- Regression tests `REG-PROLINE-001`, `REG-PROLINE-002`, and
  `REG-PROLINE-003` from [`TESTING_PLAN.md`](TESTING_PLAN.md).
- Property test: redigesting a generated decoy preserves the approved target
  boundaries for all generated valid sequences.
- Differential tryptic digestion of curated fixtures against an independent
  implementation.

### AUD-002: Target-identical decoys and peptide collisions are allowed silently

**Severity:** High
**Status:** Confirmed

#### Evidence

Shuffle initializes the best candidate to the original peptide and executes
the candidate loop zero times when `num_shuffles` is zero in
[`src/decoy_generation.rs`](src/decoy_generation.rs#L67). Configuration accepts
zero without validation in [`src/config.rs`](src/config.rs#L42).

The shuffle code also explicitly returns the original for one-residue peptides
and two-residue peptides ending in K/R. Reverse and shuffle can both reproduce
palindromic, homopolymeric, or otherwise invariant sequences. No code compares
the result with its target or with any database-wide target peptide set.

#### Why this is a problem

A header prefix alone does not make an identical sequence a meaningful decoy.
Identical target/decoy peptides create ambiguous database entries and can
distort target-decoy competition depending on the downstream search engine's
protein inference and tie handling. Silent collisions also prevent users from
assessing decoy quality.

#### Proposed remediation

1. Reject `--num-shuffles=0` at configuration parsing.
2. Define collision scope: protein identity, zero-missed-cleavage peptide
   identity, all searched missed-cleavage peptides, target-decoy overlap, and
   decoy-decoy overlap.
3. Require a distinct candidate whenever a valid constrained permutation
   exists.
4. Retry candidate generation up to an explicit bound, then classify the case
   as unavoidable rather than silently succeeding.
5. Count collisions and include the counts in stderr/log summary output.
6. If global target-peptide collision prevention is required, use a deliberate
   two-pass design or a precomputed target peptide index; do not pretend that a
   one-record streaming pass can detect future target peptides.
7. Document downstream implications and exit/warning policy when collision
   thresholds are exceeded.

#### Closure evidence

- `REG-SHUFFLE-000` and `REG-COLLISION-001` through `003`.
- Curated short, palindromic, repeated-residue, and low-complexity fixtures.
- Release report containing unchanged-protein, unchanged-peptide,
  target-decoy-overlap, and unavoidable-collision rates.

### AUD-003: Fragment similarity is an approximate nominal-mass set intersection

**Severity:** High
**Status:** Confirmed implementation; scientific acceptance requires review

#### Evidence

Fragment masses are accumulated from both ends, rounded to `i64`, and inserted
into one `HashSet` in
[`src/decoy_generation.rs`](src/decoy_generation.rs#L130). Candidate similarity
is the count of unique rounded values in the intersection of two sets in
[`src/decoy_generation.rs`](src/decoy_generation.rs#L158).

Consequences include:

- b-like and y-like series are merged, so a mass from one series can match a
  mass from the other.
- Ion identity and cleavage ordinal are not represented.
- Equal rounded masses within one peptide are deduplicated.
- Monoisotopic residue sums are rounded to nominal whole-Dalton values.
- Ion-series chemical offsets and charge states are not modeled.
- The variables named `y_mass` and `b_mass` accumulate the opposite terminal
  directions from the conventional names; the merged set currently hides the
  labeling error.

Omitting a constant offset can cancel for within-series comparisons, but it is
not harmless once different series are merged into one untyped set.

#### Why this is a problem

The README describes selection by shared fragment-ion masses. The current
metric is one possible heuristic, but not a precise or documented fragment-ion
similarity model. Candidate selection can therefore prefer a different shuffle
than a correctly specified mass-tolerance and ion-series comparison would.

#### Proposed remediation

1. Specify the scientific scoring model before changing code:
   - supported ion series;
   - included cleavage positions;
   - neutral versus charged mass;
   - charge states;
   - monoisotopic versus average mass;
   - tolerance and units;
   - whether repeated ion occurrences count separately;
   - whether cross-series matches count.
2. Represent an ion with enough identity to implement the specification, for
   example series plus mass bin rather than a bare nominal mass.
3. Prefer exact integer mass units or carefully bounded floating-point
   comparisons to repeated whole-Dalton rounding.
4. Independently calculate expected ions for small peptides and compare with a
   trusted proteomics implementation or reviewed tables.
5. Report the selected score semantics in documentation and release metadata.

#### Closure evidence

- Manual ion-series tests for several short peptides.
- Boundary tests around the chosen mass tolerance.
- Isobaric and near-isobaric residue tests.
- Statistical comparison of old and approved scoring across a pinned reference
  proteome, reviewed before output changes are accepted.

### AUD-004: Unknown residues are assigned mass zero during shuffle scoring

**Severity:** High
**Status:** Confirmed

#### Evidence

The mass table includes the canonical amino acids plus U and O, but not B, J,
X, or Z. Any missing character, including lowercase input or internal
punctuation, prints a warning and contributes `0.0` in
[`src/decoy_generation.rs`](src/decoy_generation.rs#L142).

The warning is produced for the original peptide and potentially for every
shuffle candidate and every encounter direction, causing repeated stderr
output.

#### Why this is a problem

Ambiguous residue X is common in real protein FASTA databases. Mass zero makes
all fragments crossing that residue scientifically incorrect and can change
which shuffle is selected. Repeated warnings can be so numerous that the
important diagnostic is effectively lost. Reverse mode does not score masses,
so the same input behaves differently by method without an explicit policy.

#### Proposed remediation

1. Define the accepted sequence alphabet and ambiguity policy.
2. Validate and normalize a complete record before writing its target or
   decoy.
3. Return a typed error for residues that cannot be scored, or implement a
   scientifically approved ambiguity treatment that does not invent a zero
   mass.
4. Aggregate warnings by residue and record if a warning policy is selected.
5. Apply the same input validity contract to reverse and shuffle modes.

#### Closure evidence

- One focused case for every canonical, U/O, ambiguity, lowercase, and invalid
  character category.
- No mass-zero fallback on an unsupported residue.
- No repeated per-candidate warning flood.

### AUD-005: FASTA structure and sequence contents are not validated

**Severity:** High
**Status:** Confirmed

#### Evidence

The reader treats any line beginning with `>` as a header and concatenates all
other trimmed lines into the current sequence in
[`src/fasta_processing.rs`](src/fasta_processing.rs#L27). It does not validate
header presence, header contents, empty sequences, sequence characters,
comments, duplicates, or existing decoys.

Specific behaviors include:

- Text before the first header is retained and becomes part of the first later
  record.
- A sequence-only file with no header completes successfully with zero records.
- Consecutive headers create an empty sequence record.
- Leading whitespace before `>` turns a header-looking line into sequence text.
- Duplicate and already-prefixed decoy records are processed again.

#### Why this is a problem

Silent acceptance of malformed biological input can emit a syntactically
plausible combined database with corrupted sequences or an unexpected record
count. Users may not discover the problem until after a long search, if at all.

#### Proposed remediation

1. Implement an explicit FASTA parser state machine with line numbers.
2. Validate that sequence content occurs only inside a record.
3. Apply the approved header, empty-record, comment, whitespace, encoding, and
   residue policies.
4. Return typed errors containing the path, line, record identifier, and
   offending character where applicable.
5. Decide how to handle duplicate accessions and input that already contains
   the configured decoy prefix.
6. Validate a record before emitting any part of that record.

#### Closure evidence

- Full FASTA matrix in [`TESTING_PLAN.md`](TESTING_PLAN.md), including
  `REG-FASTA-001` through `003`.
- Property/fuzz tests over raw bytes and structured malformed FASTA.
- Successful output reparses under the same formal parser.

### AUD-006: The project has no substantive automated tests or scientific oracle

**Severity:** High
**Status:** Confirmed

#### Evidence

There are no `#[test]`, `#[cfg(test)]`, integration-test files, test fixtures,
benchmarks, property tests, fuzz targets, or differential reference results in
the audited revision. The CI workflow invokes `cargo test`, but that command
runs zero project tests.

CI also lacks formatting, Clippy, documentation, coverage, mutation, Miri,
fuzz, security-audit, scientific-validation, and performance jobs.

#### Why this is a problem

Core behavior depends on cleavage rules, sequence transformation, mass
calculation, randomness, cache state, parsing, and streaming I/O. Without
tests, small refactors or dependency upgrades can silently change biological
output. A passing build proves type correctness, not proteomics correctness.

#### Proposed remediation

Implement [`TESTING_PLAN.md`](TESTING_PLAN.md) in order:

1. Approve the behavioral specification and toolchain policy.
2. Add black-box tests before refactoring.
3. Introduce behavior-preserving test seams.
4. Add unit, integration, regression, property, differential, smoke,
   performance, fuzz, Miri, coverage, and mutation testing.
5. Require an archived scientific validation report for releases.

#### Closure evidence

- Every requirement maps to a test.
- Named regressions exist for every finding that changes behavior.
- Cross-platform and minimum-supported-Rust CI is green.
- Independent digestion comparison and representative decoy-quality metrics
  meet approved criteria.

### AUD-007: The hard-coded minimum similarity score of two is not universally valid

**Severity:** Medium
**Status:** Confirmed logical defect

#### Evidence

For any peptide ending in K/R, the shuffle loop assumes the minimum possible
shared-fragment score is two and stops when that score is observed in
[`src/decoy_generation.rs`](src/decoy_generation.rs#L80).

The score is based on a `HashSet` of rounded integer masses. Distinct invariant
ions can collapse to the same set value. In `GAK`, for example, the body mass
`G + A` and terminal K both round to 128, so a valid rearrangement can share
only one unique set value.

#### Why this is a problem

The loop may stop when it sees score two even though a later candidate could
score one. That contradicts the promise to select the least-similar candidate.
Even when output is unaffected, incorrect early stopping changes RNG
consumption and downstream reproducibility.

#### Proposed remediation

1. Remove early stopping until the approved score has a proven lower bound.
2. If early stopping is retained, compute a safe bound for the exact peptide,
   constraints, and scoring representation.
3. Exhaustively enumerate valid permutations for short peptides in tests and
   verify that the algorithm never stops above the attainable minimum.

#### Closure evidence

- `REG-MASS-002` using `GAK` and additional collision cases.
- Candidate-injection tests proving selection of the true minimum.
- Benchmark showing whether early stopping is valuable enough to retain.

### AUD-008: Trypsin digestion is quadratic in protein length

**Severity:** Medium
**Status:** Confirmed by algorithmic inspection

#### Evidence

The digestion loop iterates over every character, but on each iteration creates
a new character iterator and calls `nth(i + 1)` from the beginning of the
sequence in [`src/protease.rs`](src/protease.rs#L15). Total character traversal
is proportional to `1 + 2 + ... + n`, or O(n²).

#### Why this is a problem

Proteome FASTAs contain millions of residues, and some individual proteins are
very long. The quadratic implementation wastes CPU, makes worst-case runtime
unpredictable, and contradicts the project's performance goals.

#### Proposed remediation

Use a single linear lookahead traversal, for example a `Peekable` character
iterator, or validated ASCII byte indexing. Preserve the exact cleavage
semantics and emitted peptides.

Do not optimize blindly: first add digestion correctness tests and Criterion
scaling benchmarks, then replace the loop and record before/after results.

#### Closure evidence

- Identical digestion results for the full curated and generated suite.
- Benchmark sizes from 100 through 1,000,000 residues.
- A 10x input increase demonstrates approximately 10x rather than 100x work.

### AUD-009: The shuffle peptide cache grows without a bound

**Severity:** Medium
**Status:** Confirmed

#### Evidence

One `HashMap<String, String>` is created for the full FASTA run in
[`src/fasta_processing.rs`](src/fasta_processing.rs#L24), and every unique
peptide encountered in shuffle mode is inserted in
[`src/decoy_generation.rs`](src/decoy_generation.rs#L54). Entries are never
evicted. The cache is created even for reverse mode, although it remains empty.

#### Why this is a problem

FASTA parsing is otherwise record-streaming, but memory usage in shuffle mode
scales with the number and total length of unique peptides in the entire
database. Large or highly diverse databases can therefore consume substantial
memory, and current logging exposes no cache or peak-memory statistics.

#### Proposed remediation

Preferred design:

1. Derive a stable per-peptide RNG seed from the user seed, method parameters,
   and peptide bytes using a documented stable hash.
2. Generate the same peptide mapping independently of encounter order.
3. Remove the correctness requirement for an unbounded cache.
4. Retain only a measured, bounded optimization cache if benchmarks justify it.

Alternative designs must document the memory bound and preserve deterministic
mapping after eviction.

#### Closure evidence

- Memory benchmark across increasing unique-peptide counts.
- `REG-MEMORY-001`.
- Same peptide mapping with cache disabled, cold, warm, or evicted.

### AUD-010: Shuffle results depend on database order and preceding unique peptides

**Severity:** Medium
**Status:** Confirmed

#### Evidence

A single seeded `StdRng` is advanced as each previously unseen peptide is
processed in [`src/fasta_processing.rs`](src/fasta_processing.rs#L24). The cache
ensures repeated occurrences within that run reuse a mapping, but the first
mapping depends on how much RNG state earlier unique peptides consumed.

#### Why this is a problem

Reordering proteins, adding an unrelated contaminant database, or removing a
duplicate can change decoys for later peptides while the seed remains the same.
That makes comparison across database revisions difficult and weakens the
meaning of a user-supplied reproducibility seed.

#### Proposed remediation

Use deterministic per-peptide random streams derived from a stable combination
of global seed, peptide sequence, decoy method, protease, scoring version, and
relevant parameters. Do not use Rust's unspecified default hash algorithm for
persistent scientific output.

Version the mapping/scoring algorithm so an intentional future change can be
reported and reproduced.

#### Closure evidence

- `REG-REPRO-001` and `REG-REPRO-002`.
- Record reorder, insertion, deletion, and duplicate-count property tests.
- Cross-platform exact seeded goldens.

### AUD-011: YARP silently rewrites target records and removes trailing stop markers

**Severity:** Medium
**Status:** Confirmed

#### Evidence

All sequence lines are concatenated and rewritten as one line in
[`src/fasta_processing.rs`](src/fasta_processing.rs#L27). Every trailing `*` is
removed by [`src/decoy_generation.rs`](src/decoy_generation.rs#L33), and the
modified sequence is emitted as the target as well as used for the decoy.

#### Why this is a problem

The utility appears to add decoys, but it also transforms target records.
Removing conventional terminal stop markers may be desirable, yet doing it
silently makes byte-level provenance and reproducibility harder. Removing
multiple trailing stars can also hide malformed input.

#### Proposed remediation

1. Define target normalization explicitly in the behavior specification.
2. Report normalization counts.
3. Consider a named option for stop-marker normalization, with a documented
   default chosen for downstream compatibility.
4. Reject internal or repeated stop markers unless deliberately supported.
5. Preserve target headers exactly and document line-wrapping behavior.

#### Closure evidence

- One, multiple, internal, and absent stop-marker tests.
- Golden tests demonstrating approved target normalization.
- Release report includes the number of normalized records.

### AUD-012: A writable log beside the input FASTA is mandatory

**Severity:** Medium
**Status:** Confirmed

#### Evidence

Before opening the input for processing, `main` constructs `<input>.log` using
the path's display string and opens it with create/truncate in
[`src/main.rs`](src/main.rs#L29). Failure to open this log terminates the
program, even though the primary output is stdout.

#### Why this is a problem

Read-only reference databases, container mounts, shared installations, and
workflow-managed inputs are common. YARP cannot process them unless their
directory also permits a sidecar log. Appending `.log` to `Path::display()` can
also mishandle non-UTF-8 paths.

#### Proposed remediation

1. Make stderr sufficient by default.
2. Add an explicit optional `--log-file` path if persistent logging is needed.
3. Use `PathBuf`/`OsString` operations rather than formatting a display path.
4. If a default sidecar remains, provide a disable option and do not make
   generation depend on it.
5. Test read-only input mounts under a non-root Docker user.

#### Closure evidence

- `REG-IO-001`.
- Native and Docker smoke tests with read-only input.
- Unicode and non-UTF path handling where supported.

### AUD-013: Streaming failures can leave a plausible-looking partial output database

**Severity:** Medium
**Status:** Confirmed operational behavior

#### Evidence

Targets and decoys are written directly to stdout record by record. Reader or
writer errors propagate after earlier records have already been emitted in
[`src/fasta_processing.rs`](src/fasta_processing.rs#L27). A shell-redirection
target remains on disk after the process exits with an error.

A failure can also occur between writing a target and its decoy, leaving an odd
record count.

#### Why this is a problem

The partial file can still look like valid FASTA. If workflow code ignores or
loses the exit status, it may be used as a truncated target-decoy database.

#### Proposed remediation

1. Document that stdout is streaming and non-atomic.
2. Add an optional `--output-file` mode that writes to a temporary file in the
   destination directory, flushes and closes successfully, then atomically
   renames it where supported.
3. Validate each complete input record before writing its target.
4. Keep target and decoy serialization together as one logical operation.
5. Emit a final machine-readable or logged completion summary containing input
   and output counts and, optionally, output checksum.
6. Require workflow callers to check the exit code.

#### Closure evidence

- Injected reader, writer, and flush failures at each output boundary.
- `REG-IO-002`.
- Atomic-output integration tests for explicit output-file mode.

### AUD-014: Protease behavior is split from hard-coded K/R rearrangement logic

**Severity:** Medium
**Status:** Confirmed architectural coupling

#### Evidence

The `Protease` enum and digestion dispatch live in
[`src/config.rs`](src/config.rs#L10) and
[`src/protease.rs`](src/protease.rs#L5), but decoy generation independently
checks literal K/R endings in multiple functions in
[`src/decoy_generation.rs`](src/decoy_generation.rs#L37).

#### Why this is a problem

The enum appears extensible, but adding another protease only to the digestion
module would produce incorrect terminal preservation and shuffle constraints.
Trypsin's proline context is already lost across this module boundary.

#### Proposed remediation

Create one safe, documented protease abstraction that supplies:

- cleavage predicate and context;
- digest coordinates;
- which termini or context constraints rearrangement must preserve;
- validation that a generated sequence redigests correctly.

Keep enum dispatch if the set remains small; dynamic trait objects and an
enzyme plugin architecture are unnecessary.

#### Closure evidence

- No K/R-specific logic remains outside the trypsin rule implementation unless
  justified by the public decoy algorithm.
- Protease neighbor-table and rearrangement-boundary tests share the same
  formal contract.

### AUD-015: Hard-coded process I/O and a binary-only design impede direct testing

**Severity:** Medium
**Status:** Confirmed

#### Evidence

The project has only `main.rs`; there is no library target. `process_fasta`
opens the configured path and hard-codes `std::io::stdout()` in
[`src/fasta_processing.rs`](src/fasta_processing.rs#L14). Its log-file argument
is unused. Core shuffle functions are private and coupled to `Config` and
`StdRng`.

#### Why this is a problem

Tests cannot cheaply inject an in-memory FASTA, failing writer, known shuffle
candidates, or alternate diagnostics. The easiest current test path is a child
process with filesystem side effects, which discourages focused coverage and
makes failure branches hard to reach.

#### Proposed remediation

Follow Phase 2 of [`TESTING_PLAN.md`](TESTING_PLAN.md):

- create a minimal library target;
- use generic `BufRead` and `Write` boundaries;
- separate parsing, normalization, generation, scoring, and serialization;
- make candidate selection a pure function;
- keep public API surface small;
- test private details in module test blocks.

The refactor must be behavior-preserving under preexisting black-box goldens.

#### Closure evidence

- In-memory end-to-end test with `Cursor` and `Vec<u8>`.
- Deterministic failing-reader/writer tests.
- `main.rs` contains only CLI, adapter, and exit/reporting logic.

### AUD-016: CI performs a nominal test command but lacks tests and quality gates

**Severity:** Medium
**Status:** Confirmed

#### Evidence

The main workflow builds, runs empty `cargo test`, and invokes `--help` in
[`.github/workflows/push.yml`](.github/workflows/push.yml#L27). It does not run
formatting, Clippy, doctests with meaningful examples, cross-platform tests,
minimum-Rust checks, audit, coverage, fuzzing, Miri, mutation testing,
benchmarks, or scientific validation.

The project also does not declare an MSRV or pin a repository toolchain, while
the Docker builder uses a fixed Rust version and CI uses floating stable.

#### Why this is a problem

Build success can mask lint regressions, compiler-version drift, packaging
differences, and scientifically incorrect behavior. A floating stable compiler
also makes failures appear without a source change.

#### Proposed remediation

Implement the CI tiers in [`TESTING_PLAN.md`](TESTING_PLAN.md):

- pinned toolchain and declared MSRV;
- formatting and `clippy::pedantic` with warnings denied;
- real unit, integration, regression, property, and doctests;
- Linux/macOS/Windows matrix;
- scheduled Miri, fuzz, coverage, mutation, benchmark, and dependency audit;
- release scientific validation and packaged-artifact smoke tests.

Update action versions deliberately and pin high-risk release actions to
reviewed revisions or commit SHAs according to repository policy.

#### Closure evidence

- Required CI checks are branch-protected.
- CI reports a nonzero meaningful test count.
- The supported compiler matrix is documented and green.

### AUD-017: Configuration validation is incomplete and partly process-exiting

**Severity:** Medium
**Status:** Confirmed

#### Evidence

`Config::new` returns a `Result`, but calls `Self::parse()`, which handles
ordinary Clap parse errors by exiting the process rather than returning them in
[`src/config.rs`](src/config.rs#L47). Custom validation checks only `exists()`.

It does not reject:

- directory inputs;
- zero shuffles;
- pathologically large shuffle counts;
- empty or unsafe-looking prefixes;
- irrelevant shuffle parameters in reverse mode;
- an input that cannot be opened or read.

#### Why this is a problem

Process-exiting parsing is difficult to unit-test as a library. Late validation
can create/truncate a log before discovering the input is unusable. Unbounded
shuffle counts permit accidental extreme runtimes.

#### Proposed remediation

1. Separate `try_parse_from` from semantic validation.
2. Return a typed configuration error from library-callable paths.
3. Open and retain the input file once validation succeeds rather than relying
   on an existence check followed by a later open.
4. Enforce `num_shuffles >= 1` for shuffle mode and define a practical resource
   policy for very large values.
5. Validate the prefix according to the header contract.
6. Warn or reject method-irrelevant options consistently.

#### Closure evidence

- Direct unit tests for every valid and invalid configuration branch.
- No test requires intercepting an unexpected process exit from library code.

### AUD-018: Version values and release behavior can drift across files and artifacts

**Severity:** Medium
**Status:** Confirmed maintenance risk

#### Evidence

Version `1.3.0` is duplicated in:

- [`Cargo.toml`](Cargo.toml#L1);
- [`src/main.rs`](src/main.rs#L15);
- [`src/config.rs`](src/config.rs#L18);
- [`Dockerfile`](Dockerfile#L27).

Release workflows derive tags independently. Binary and Docker workflows use
different release event types, and the Docker workflow also runs on every
`v*` tag push in
[`.github/workflows/release_docker.yml`](.github/workflows/release_docker.yml#L1).

#### Why this is a problem

A release can report inconsistent versions in `--version`, logs, Cargo
metadata, Docker labels, filenames, and tags. Inconsistent scientific software
versions make exact reproduction and support harder.

#### Proposed remediation

1. Use `env!("CARGO_PKG_VERSION")` for binary and Clap version reporting.
2. Pass versioned OCI labels from the release workflow or derive them from one
   validated package version.
3. Add a CI test that tag, Cargo version, binary version, image label, and
   artifact name agree.
4. Review release event triggers so each artifact is built exactly once from
   the intended tag commit.
5. Archive toolchain and dependency-lock information with the release.

#### Closure evidence

- One source of semantic version truth.
- Packaged-artifact smoke test verifies version agreement.

### AUD-019: Shuffle scoring repeatedly allocates lookup maps and temporary sets

**Severity:** Low
**Status:** Confirmed

#### Evidence

Every fragment calculation reconstructs the amino-acid `HashMap` in
[`src/decoy_generation.rs`](src/decoy_generation.rs#L117). Each candidate also
allocates a character vector and fragment set. Similarity allocates another
`HashSet` merely to count the intersection in
[`src/decoy_generation.rs`](src/decoy_generation.rs#L164).

#### Why this is a problem

Fragment calculation runs for every unique peptide and shuffle candidate.
Small repeated allocations can dominate shuffle runtime and allocator traffic,
especially with 20 candidates.

#### Proposed remediation

After scoring semantics are approved and benchmarked:

- replace the mass `HashMap` with a `const` table or a direct validated residue
  lookup;
- use `.intersection(...).count()` without collecting;
- reuse buffers where ownership remains clear;
- use validated ASCII bytes if that simplifies and accelerates indexing;
- measure allocation counts before and after.

Do not use unsafe code, SIMD, a custom allocator, or a complex pool without a
separate measured justification.

#### Closure evidence

- Criterion and allocation benchmarks.
- Identical approved fragment and candidate-selection results.

### AUD-020: Standard output is not explicitly locked and buffered for the run

**Severity:** Low
**Status:** Confirmed

#### Evidence

`process_fasta` stores `std::io::stdout()` directly and performs multiple
`writeln!` calls per target/decoy pair in
[`src/fasta_processing.rs`](src/fasta_processing.rs#L18).

#### Why this is a problem

Repeated output operations can incur avoidable locking or buffering overhead.
It is likely smaller than digestion and shuffle costs, but it is easy to
measure.

#### Proposed remediation

Move output ownership to the application boundary, lock stdout once, and wrap
it in `BufWriter` when benchmarks show a benefit. The core library should
already accept a generic writer, making this an adapter decision.

#### Closure evidence

- Full-pipeline benchmark before and after.
- Writer-failure and flush tests remain green.

### AUD-021: Logging contains dead coupling and an unused dependency

**Severity:** Low
**Status:** Confirmed

#### Evidence

- `process_fasta` receives `_log_file` but never uses it in
  [`src/fasta_processing.rs`](src/fasta_processing.rs#L14).
- The `log` crate is declared but unused in [`Cargo.toml`](Cargo.toml#L8).
- `log_and_print` writes the file first using `?`, so a file write failure
  prevents the intended message from being printed to stderr in
  [`src/utils.rs`](src/utils.rs#L6).

#### Why this is a problem

Dead parameters obscure ownership, unused dependencies expand maintenance
surface, and logging failure can hide the status message that would otherwise
help diagnose the run.

#### Proposed remediation

- Remove the unused `log` dependency unless a deliberate logging facade is
  adopted.
- Remove the unused processing parameter.
- Treat stderr and optional file logging as separate sinks with an explicit
  failure policy.
- Return or aggregate logging errors without suppressing critical stderr
  diagnostics.

#### Closure evidence

- No unused dependencies or parameters.
- Injected diagnostic-writer failure test.

### AUD-022: The container entrypoint does not invoke YARP by default

**Severity:** Low
**Status:** Confirmed

#### Evidence

The Docker image entrypoint is a shell script that only executes the arguments
provided in [`entrypoint.sh`](entrypoint.sh#L1) and
[`Dockerfile`](Dockerfile#L38). Users must specify `yarp` after the image name.

#### Why this is a problem

This differs from the normal expectation for a single-purpose CLI image and
makes invocation easy to get wrong. The image also defaults to root unless the
caller supplies `--user`, which the README does but automated workflows may
omit.

#### Proposed remediation

- Prefer `ENTRYPOINT ["/usr/local/bin/yarp"]` and pass YARP arguments directly.
- Decide whether to provide a default non-root user or continue documenting
  caller-supplied UID/GID for bind mounts.
- Test no-argument, help, non-root, read-only input, and writable output cases.
- Keep `exec` semantics if a wrapper remains.

#### Closure evidence

- Docker smoke tests execute the documented command exactly.
- Native and container outputs match.

### AUD-023: README descriptions and examples contain inaccuracies

**Severity:** Low
**Status:** Confirmed

#### Evidence

[`README.md`](README.md#L5) describes K/R as an example of an “n-terminal”
fixed residue, while the code fixes peptide C-terminal K/R. The macOS, Linux,
and Docker examples use Windows-style `c:\data\...` paths. The Linux note says
shuffle overrides the “default shuffle method,” but the actual default is
reverse.

The README also does not explain target normalization, mandatory sidecar
logging, malformed-input policy, unknown-residue behavior, collision behavior,
or the approximation used for fragment scoring.

#### Why this is a problem

Users may misunderstand the biological algorithm or copy commands that do not
fit their platform. Missing behavioral caveats make exact reproduction and
scientific interpretation harder.

#### Proposed remediation

- Correct C-terminal terminology and platform paths.
- State that reverse is the default.
- Document normalization, output ordering, logging, supported alphabet,
  collision policy, reproducibility scope, and scoring definition.
- Test README commands as smoke tests.

#### Closure evidence

- Documentation review against `--help` and the behavior specification.
- CI executes all runnable README examples.

### AUD-024: Cargo package metadata is incomplete

**Severity:** Low
**Status:** Confirmed

#### Evidence

[`Cargo.toml`](Cargo.toml#L1) declares name, version, and edition but omits
license, repository, homepage, description, readme, keywords, categories, and a
declared minimum Rust version.

#### Why this is a problem

Incomplete metadata weakens provenance and packaging clarity and makes it
harder for automated tooling and users to identify compatibility and licensing
without inspecting other files.

#### Proposed remediation

Add accurate package metadata, including:

- `license = "Apache-2.0"`;
- repository URL;
- description and README;
- `rust-version` after the MSRV decision;
- appropriate keywords/categories if publication is intended.

Validate with `cargo metadata` and packaging checks.

#### Closure evidence

- Metadata agrees with LICENSE, README, release artifacts, and Docker labels.

## Positive observations

The audit also found several good foundations worth preserving:

- No unsafe Rust is present.
- The code is small enough to reason about comprehensively.
- Configuration, FASTA processing, digestion, generation, and logging are
  already separated into modules.
- Dependencies are few and `Cargo.lock` is committed.
- Shuffle uses a user-visible seed and repeated peptides reuse the same mapping
  within a run.
- Input reading is buffered and ordinary I/O errors are generally propagated.
- Processing retains one current protein rather than loading the full FASTA.
- Reverse and shuffle preserve the amino-acid multiset of each initially
  digested segment.
- Generic `Write` parameters already exist for some serialization functions,
  providing a starting point for testable I/O.
- The Docker wrapper uses `exec`, so signals are not trapped by an extra shell
  process after the command starts.

These strengths should be retained while addressing the findings. In
particular, remediation should not introduce unsafe code, speculative
concurrency, or an elaborate abstraction framework.

## Intentional current limitations

The following are limitations rather than defects unless project requirements
change:

- Only trypsin is supported.
- Only pseudo-reverse and pseudo-shuffle are supported.
- Input is uncompressed text FASTA; gzip is not supported.
- Primary output is stdout; there is no output-path option.
- Processing is single-threaded.
- There is no reusable public library API in `v1.3.0`.

The public documentation should state these limits. A feature should be added
only with a clear user requirement, specification, tests, and benchmark where
appropriate.

## Recommended remediation order

### Priority 0: Establish safety rails

1. Approve [`TESTING_PLAN.md`](TESTING_PLAN.md) and the applicable Rust coding
   principles.
2. Decide the MSRV and pin the toolchain.
3. Write the behavior specification, especially alphabet, trypsin/proline,
   collision, scoring, normalization, and reproducibility contracts.
4. Add black-box CLI and golden tests before refactoring.

### Priority 1: Prevent silent scientifically invalid output

1. Implement strict, contextual FASTA and residue validation (`AUD-004`,
   `AUD-005`).
2. Reject zero shuffles and add collision detection/reporting (`AUD-002`).
3. Make rearrangement preserve the approved tryptic boundary invariant
   (`AUD-001`).
4. Correct and independently validate the scoring definition (`AUD-003`,
   `AUD-007`).

Each correction must be introduced through a failing specification test and
merged only when the new regression and the prior suite are green.

### Priority 2: Make results reproducible and scalable

1. Replace the quadratic digestion traversal (`AUD-008`).
2. Make shuffle mapping peptide-local and order-independent (`AUD-010`).
3. Remove or bound the database-wide cache (`AUD-009`).
4. Optimize scoring allocations only after approved scoring benchmarks
   (`AUD-019`).

### Priority 3: Improve architecture and operations

1. Add the library/test seams (`AUD-014`, `AUD-015`).
2. Make logging optional and path-safe (`AUD-012`, `AUD-021`).
3. Define atomic output-file behavior and partial-stream semantics (`AUD-013`).
4. Make target normalization explicit (`AUD-011`).
5. Add full CI quality tiers (`AUD-016`).

### Priority 4: Harden packaging and documentation

1. Remove version duplication and verify release provenance (`AUD-018`).
2. Improve container invocation and non-root testing (`AUD-022`).
3. Correct and test documentation (`AUD-023`).
4. Complete package metadata (`AUD-024`).

## Audit closure criteria

The audit should be considered closed only when:

- Every finding has an owner, disposition, and linked test or measurement.
- High-severity findings are fixed or explicitly rejected through documented
  scientific review.
- The complete fast test suite passes on every pull request.
- Cross-platform, differential, fuzz, Miri, benchmark, mutation, and audit jobs
  run at the cadence defined in [`TESTING_PLAN.md`](TESTING_PLAN.md).
- Representative-proteome reports show approved cleavage, collision,
  similarity, reproducibility, and performance behavior.
- Release artifacts include version, toolchain, dependency-lock, fixture, and
  scientific-validation provenance.

# YARP Rust Coding Rules

## Status and scope

This document is the normative coding standard for all future YARP Rust code,
refactoring, tests, benchmarks, build changes, and code reviews. It converts the
project's Rust development checklist into rules appropriate for this codebase.

These rules apply together with:

- [`AUDIT.md`](AUDIT.md), which records known problems and proposed remedies;
- [`TESTING_PLAN.md`](TESTING_PLAN.md), which defines the testing and validation
  program; and
- the future `docs/behavior-spec.md`, which will define approved scientific
  behavior.

If a proposed change conflicts with an approved scientific requirement, the
scientific requirement wins. If a rule here is inappropriate for a specific
case, use the documented exception process rather than silently ignoring it.

## Normative language

- **MUST** and **MUST NOT** are required for merge.
- **SHOULD** and **SHOULD NOT** are expected; a deviation needs a written reason
  in the code review.
- **MAY** identifies an acceptable option, not a default requirement.

## Engineering priorities

When goals conflict, use this order:

1. Scientific correctness and preservation of approved biological invariants.
2. Explicit, contextual failure instead of plausible but invalid output.
3. Reproducibility and deterministic behavior.
4. Safe Rust and memory correctness.
5. Clear ownership, minimal APIs, and maintainability.
6. Cross-platform reliability.
7. Measured performance and bounded memory.
8. Convenience and implementation brevity.

Performance MUST NOT be traded for unapproved changes in scientific output.
Concise code MUST NOT be preferred over code whose biological and error
semantics are easier to review.

## Scientific integrity rules

### Behavior must be specified

- A change that can alter a peptide, cleavage boundary, header, residue policy,
  fragment mass, score, random mapping, collision result, or output record MUST
  identify the behavior requirement it implements.
- New scientific behavior MUST be added to `docs/behavior-spec.md` before or in
  the same change as the implementation.
- Expected scientific results MUST be independently derived. A test MUST NOT
  call the production implementation to generate its own expected output.
- Intentional changes to generated decoy sequences MUST include a reviewed
  golden diff, explanation, seed and parameter set, and impact analysis on
  representative data.
- A warning MUST NOT substitute for an error when continuing would produce a
  scientifically undefined result.

### Biological invariants are explicit

- Protein and peptide invariants MUST be named in code documentation and tests,
  not left implicit in loops or string manipulation.
- Protease cleavage semantics MUST have one authoritative implementation.
- Rearrangement code MUST validate the approved enzyme-boundary invariant.
- Residue alphabets and ambiguity handling MUST be explicit and shared by every
  decoy method.
- Target-identical decoys and target/decoy peptide collisions MUST follow the
  approved reporting and retry policy.
- Fragment-ion calculations MUST document ion series, mass convention, charge,
  tolerance, rounding, and duplicate handling.

### Scientific outputs are versioned and reproducible

- Any algorithm whose output can change independently of the package version
  SHOULD have an explicit internal algorithm/scoring version.
- A dependency upgrade that changes seeded output MUST be treated as an
  algorithm change, not a routine lockfile update.
- Release notes MUST call out changes in digestion, residue validation,
  normalization, collision handling, scoring, or deterministic mapping.

## Safe Rust rules

### Unsafe code

- The library and binary crates MUST use `#![forbid(unsafe_code)]`.
- YARP MUST use safe Rust unless a separately approved design demonstrates that
  a required capability cannot reasonably be implemented safely.
- Unsafe code MUST NOT be introduced solely for a benchmark improvement.
- An unsafe-code exception, if ever approved, MUST:
  - be confined to the smallest core abstraction;
  - expose a safe public interface;
  - document every caller and implementation safety invariant;
  - explain pointer provenance, aliasing, lifetime, initialization, alignment,
    thread-safety, and drop assumptions as applicable;
  - contain focused boundary and adversarial tests;
  - pass Miri for every reachable supported path;
  - include benchmark evidence and a safe comparison implementation; and
  - receive explicit maintainer approval.
- Unsafe code MUST NOT appear in ordinary parsing, digestion, shuffling,
  scoring, file I/O, or CLI code.

### Panic-free production behavior

- Production code MUST NOT panic because of user input, file contents,
  filesystem state, output failure, integer boundaries, or unsupported data.
- Reachable production paths MUST NOT use bare `unwrap`, `expect`, `panic!`,
  `todo!`, or `unimplemented!`.
- Array and slice indexing SHOULD be replaced by iteration or checked access
  where an index derives from input.
- Integer arithmetic involving lengths, counts, offsets, masses, or configured
  limits MUST use checked or demonstrably bounded operations.
- An invariant considered impossible MUST be expressed in a type, validated at
  the boundary, or returned as an internal error. It MUST NOT rely only on a
  comment followed by an unchecked panic.
- Tests MAY use `expect` for setup invariants, but the message MUST explain the
  failed setup. Bare test `unwrap` SHOULD be avoided.

### Resource safety

- File handles, writers, and temporary files MUST rely on RAII for cleanup.
- Custom `Drop` implementations MUST NOT be added unless ordinary ownership is
  insufficient. A custom `Drop` MUST document ordering, failure, and panic
  behavior.
- Code MUST NOT intentionally leak memory with `mem::forget`, leaked boxes, or
  unbounded retained global state.
- Memory growth proportional to the database MUST be deliberate, measured,
  documented, and bounded or reported.

## Toolchain, formatting, and lint rules

### Toolchain

- The repository MUST declare `rust-version` in `Cargo.toml`.
- The repository MUST contain a pinned `rust-toolchain.toml`.
- Docker and CI MUST test an intentionally compatible toolchain.
- The minimum supported Rust version (MSRV) MUST be tested in CI.
- Test dependencies MUST NOT silently raise the effective MSRV.

### Formatting

- All Rust code MUST pass:

  ```text
  cargo fmt --all -- --check
  ```

- Formatting MUST be performed by `rustfmt`; contributors SHOULD NOT manually
  fight or selectively bypass its output.

### Clippy

- All targets and features MUST pass Clippy with warnings denied and pedantic
  lints enabled:

  ```text
  cargo clippy --all-targets --all-features -- -D warnings -W clippy::pedantic
  ```

- Production crate lint configuration SHOULD additionally reject or discourage
  unsafe code, unwrap, expect, panic, unchecked/lossy numeric casts, ignored
  results, and undocumented unsafe blocks if an exception is ever approved.
- Exact lint names and levels MUST be compatible with the pinned compiler.
- A Clippy exception MUST be:
  - attached to the narrowest item or expression possible;
  - accompanied by a comment explaining the false positive or tradeoff; and
  - reviewed as part of the change.
- Crate-wide or module-wide blanket `allow(clippy::pedantic)` is prohibited.
- A warning MUST be fixed or narrowly justified; it MUST NOT be hidden merely
  to make CI green.

## Ownership and borrowing rules

### Design ownership first

Before implementation, identify:

- who owns configuration;
- who owns the current FASTA record;
- which sequence views are borrowed;
- what state persists across records;
- who owns output and diagnostic writers; and
- which returned values must outlive the call.

Ambiguous ownership SHOULD be resolved in the design before adding clones,
reference counting, or interior mutability.

### Borrow by default at API boundaries

- Accept `&str` rather than `&String`.
- Accept slices rather than `&Vec<T>`.
- Accept `&Path` rather than `&PathBuf` when ownership is unnecessary.
- Accept generic `Read`, `BufRead`, and `Write` boundaries for testable stream
  processing.
- Return owned data only when the caller needs ownership or the value is
  constructed by the operation.
- Do not return references tied to hidden mutable global or cache state.

### Lifetimes

- Use lifetime elision when relationships are obvious.
- Add explicit lifetime annotations when they document a nontrivial relation or
  are required by the compiler.
- Do not add named lifetimes merely to demonstrate advanced Rust syntax.
- A complex lifetime design SHOULD be reconsidered for a simpler ownership
  boundary before introducing self-references or pinning.

### Cloning and `Cow`

- Every clone in a hot or database-scale path SHOULD have an ownership reason.
- Do not clone to work around an API that unnecessarily takes ownership; fix
  the API instead.
- Use `Cow` only when both borrowed and transformed forms are common enough to
  simplify the API or reduce measured allocations.
- `Cow` MUST NOT obscure when normalization changes scientific data.

### Smart pointers and interior mutability

- `Box<T>` MAY be used for large values, recursion, or trait objects when those
  needs are real.
- `Rc<T>` MUST NOT be used in code that may cross threads.
- `Arc<T>` MUST NOT be introduced before concurrency is approved.
- `Cell`, `RefCell`, `Mutex`, and `RwLock` MUST NOT be used to bypass an unclear
  ownership design.
- Interior mutability requires documentation of its invariant and why ordinary
  mutable borrowing is insufficient.
- Lock poisoning, contention, and error behavior MUST be addressed if locking
  is ever introduced.

### `Pin`, `PhantomData`, and variance

- `Pin` and self-referential structures are out of scope for the present YARP
  architecture.
- `PhantomData` MUST be used only when a type genuinely models ownership,
  lifetime, auto-trait, or variance relationships not represented by fields.
- Any use of `Pin` or `PhantomData` requires dedicated documentation and
  compile-time tests where meaningful.

## Module and API design rules

### Minimal modules and APIs

- Each module SHOULD have one clear responsibility.
- `main.rs` SHOULD contain only CLI parsing, construction of adapters, top-level
  error reporting, and process exit behavior.
- Scientific logic SHOULD live in the library crate.
- Parsing, normalization, digestion, rearrangement, scoring, serialization, and
  reporting SHOULD be independently testable.
- Public visibility MUST be the minimum needed by real consumers.
- `pub(crate)` SHOULD be preferred over `pub` for cross-module implementation
  details.
- A function MUST NOT be public solely so an integration test can call it.

### Types encode real invariants

- Use enums instead of strings for closed choices such as protease and decoy
  method.
- Use newtypes when they prevent a meaningful unit or domain error, such as
  confusing a residue mass with a score or an unchecked shuffle count with a
  validated one.
- Do not introduce a typestate machine when a constructor plus a small validated
  type expresses the same invariant more clearly.
- Invalid states SHOULD be made unrepresentable when doing so materially
  simplifies downstream scientific logic.
- Type conversions that validate data SHOULD use `TryFrom`/`FromStr`; infallible
  conversions SHOULD use `From`.

### Function design

- Functions SHOULD be small enough that inputs, outputs, side effects, errors,
  and invariants can be reviewed together.
- Pure transformations SHOULD be separated from I/O.
- A function SHOULD do one logical operation.
- Boolean parameters SHOULD be avoided when an enum communicates the choice.
- Parameter lists that repeatedly travel together SHOULD become a documented
  configuration or context type.
- Hidden global state is prohibited.
- Side effects MUST be explicit in the API or function documentation.

## Trait and generic design rules

### Use traits to express capabilities, not speculation

- Prefer generics over trait objects when the implementation set is known at
  compile time and static dispatch keeps the API simple.
- Use trait objects only when runtime heterogeneity is a real requirement.
- Object-safety, allocation, and dynamic-dispatch costs MUST be considered and
  documented when `dyn Trait` is introduced.
- Trait bounds SHOULD appear at the narrowest useful API boundary.
- Avoid overly broad bounds such as `Clone + Send + Sync + 'static` unless each
  is required.
- Associated types SHOULD be used when one implementation has one natural
  related type; generic parameters SHOULD be used when callers choose among
  multiple types.
- Default trait methods MUST preserve the documented invariant for every
  implementor.
- Blanket implementations MUST be checked for coherence surprises and future
  API constraints.

### Project-specific trait guidance

- The current closed protease set SHOULD begin with enum dispatch or a small
  internal trait if it centralizes cleavage and validation rules.
- Extension traits MAY be used to add a cohesive operation to an external type,
  but MUST NOT hide surprising allocation or I/O.
- Marker traits, supertraits, trait aliases, const traits, GATs, and complex
  associated-type systems MUST NOT be added without a concrete simplifying
  use case.
- A trait abstraction SHOULD have at least two credible implementations or
  remove an existing coupling. “We may need it later” is insufficient.

## Error handling rules

### Typed library errors

- Library functions MUST return `Result<T, E>` for fallible operations.
- Domain errors SHOULD use a custom enum, preferably with `thiserror` when
  compatible with the MSRV.
- Error variants MUST be actionable and distinguish conditions a caller may
  handle differently.
- Source errors MUST be retained with `#[source]`, transparent wrapping, or
  equivalent manual implementation.
- Errors SHOULD include relevant path, line, record ID, residue position,
  peptide, method, or parameter context.
- Large sequence contents SHOULD NOT be copied wholesale into an error when a
  concise identifier and position are sufficient.

### Application errors

- The binary MAY use `anyhow` at the outermost boundary if it improves context
  and reporting.
- `anyhow` MUST NOT replace typed domain errors in the library.
- The top level MUST map failures to documented exit behavior.
- Diagnostics MUST go to stderr or an explicit diagnostic sink; FASTA stdout
  MUST remain uncontaminated.

### Error propagation and recovery

- Prefer `?` to repetitive manual propagation when context is retained.
- Result combinators SHOULD be used when they improve clarity, not to compress
  straightforward control flow into unreadable chains.
- Recovery MUST be limited to a documented, scientifically valid alternative.
- An unsupported residue MUST NOT recover by inventing mass zero.
- A failed candidate MUST NOT recover by silently emitting the target unless
  the approved collision policy explicitly requires and reports it.
- Ignored errors require a written reason and SHOULD still be observable.

## File, path, and stream rules

### Path handling

- Use `Path` and `PathBuf` for paths through the entire API.
- Use `OsStr`/`OsString` operations when modifying a path.
- `Path::display()` is for diagnostics only; its output MUST NOT be converted
  back into an operational path.
- Code MUST work with spaces and Unicode paths on supported platforms.
- Non-UTF paths SHOULD work where the operating system and Rust APIs permit.

### Streaming

- FASTA processing SHOULD remain streaming by record unless a documented
  database-wide invariant requires multiple passes.
- Stream ownership MUST live at the application boundary; core functions accept
  readers and writers.
- Writers SHOULD be locked/buffered once per operation when benchmarks justify
  it.
- Reader and writer errors MUST propagate with context.
- Partial-output behavior MUST be documented and tested.
- An explicit output-file mode SHOULD use a temporary file and atomic rename
  where supported so failures do not leave a plausible final artifact.

### Logging and diagnostics

- Persistent logging MUST be optional or explicitly configured.
- Processing a readable input MUST NOT require write access to its directory
  unless the user selected an output there.
- Diagnostic failure MUST NOT suppress the primary error.
- Log messages MUST include algorithm version, relevant configuration, input
  identity/checksum where available, counts, collision statistics, and
  successful completion state.
- FASTA sequence data SHOULD NOT be logged unnecessarily.

## Determinism and randomness rules

- A user-visible seed MUST have a documented scope.
- Scientific output MUST NOT depend on `HashMap`/`HashSet` iteration order.
- Values serialized from unordered collections MUST be sorted or otherwise
  canonicalized.
- Persistent deterministic output MUST NOT use Rust's unspecified default hash
  behavior.
- Per-peptide random generation SHOULD derive from a documented stable input
  tuple so database reorder and unrelated insertions do not alter mappings.
- RNG algorithm and crate upgrades that affect output MUST be reviewed through
  exact seeded goldens and representative-data metrics.
- Tests MUST NOT assert that different seeds always yield different output for
  arbitrary peptides; constrained and low-complexity peptides can collide.
- Random tests MUST print or persist the seed needed to reproduce a failure.

## Numeric and scientific-computation rules

- Units MUST appear in type names, variable names, or documentation.
- Floating-point equality MUST NOT be used without an explicitly exact
  representation and proof.
- Mass tolerances and rounding MUST be centralized and tested at boundaries.
- Prefer integer fixed units when they accurately represent the approved mass
  model and reduce platform ambiguity.
- Numeric casts MUST be checked for range and precision loss.
- Accumulators MUST have a documented maximum and sufficient type width.
- NaN, infinity, negative zero, and overflow behavior MUST be considered when
  floating-point input or derived values can reach them.
- Set semantics MUST NOT accidentally discard scientifically meaningful repeated
  occurrences.
- Isobaric and near-isobaric residues MUST have intentional tests.
- Variable names for N-terminal and C-terminal ion series MUST match the
  scientific convention used in documentation.

## Performance rules

### Benchmark before optimizing

- A performance change MUST identify a benchmark or profile showing the
  bottleneck.
- Before/after measurements MUST use the same inputs, compiler profile,
  toolchain, and host conditions.
- Performance-critical paths include FASTA parsing, digestion, candidate
  generation, fragment scoring, serialization, and peptide mapping state.
- Big-O behavior MUST be considered before micro-optimization.
- Scaling benchmarks MUST accompany changes to loops over proteins, peptides,
  residues, fragments, or candidates.

### Allocation and data layout

- Avoid rebuilding immutable lookup structures in an inner loop.
- Avoid collecting an iterator solely to count, search, or compare when a
  direct iterator operation is clear.
- Reuse buffers only when ownership remains understandable and benchmarks show
  value.
- Validated ASCII byte processing MAY replace Unicode character traversal when
  the sequence contract guarantees ASCII and tests enforce that boundary.
- Zero-allocation APIs are preferred only when they remain clear and do not
  leak implementation lifetime complexity into callers.
- Memory layout changes, small-vector optimizations, arenas, pools, and custom
  allocators require allocation profiles and representative-data benchmarks.

### Advanced optimization

- SIMD intrinsics require a demonstrated hotspot, portable fallback, feature
  detection, scientific equivalence tests, and a safety review.
- Link-time optimization and PGO are release-profile decisions and MUST be
  measured for build cost, binary size, startup, and runtime impact.
- Assembly inspection MAY verify an optimization assumption but MUST NOT replace
  benchmarks or correctness tests.
- Const evaluation and const data SHOULD be used for truly immutable lookup
  information when it improves clarity or removes runtime construction.
- Const generics MUST NOT be introduced unless a compile-time dimension is a
  real part of the domain API.

### Memory targets

- Peak resident memory MUST be measured for representative reverse and shuffle
  workloads.
- Cache size and growth MUST be observable.
- A cache whose size scales with every unique database peptide requires an
  approved bound or a documented database-scale memory model.
- A performance regression threshold MUST be based on stable measurements, not
  arbitrary timing in a normal unit test.

## Testing rules

All testing MUST follow [`TESTING_PLAN.md`](TESTING_PLAN.md).

### Tests required with code

- Every bug fix MUST include a regression test that fails before the fix.
- Every new public behavior MUST include unit and integration coverage at the
  appropriate boundary.
- Every parser or configuration change MUST cover valid, invalid, boundary, and
  I/O failure cases.
- Every scientific algorithm change MUST cover manual examples, invariants, and
  representative end-to-end behavior.
- Every deterministic-output change MUST include a reviewed golden diff.
- Performance fixes MUST include benchmarks.
- Error paths MUST be tested with injected failures rather than left to code
  inspection.

### Unit tests

- Private algorithm tests belong in `#[cfg(test)]` modules near the code.
- Unit tests SHOULD test one behavior and use names that state the expected
  outcome.
- Table-driven tests SHOULD identify the failing case clearly.
- Assertions MUST compare meaningful domain values, not merely “did not panic.”

### Integration and smoke tests

- Integration tests MUST exercise the public library and compiled binary.
- Filesystem tests MUST use isolated temporary directories.
- CLI tests MUST assert exit status, stdout, stderr, and side effects.
- Output MUST be reparsed and validated, not compared only as opaque text.
- README and Docker commands MUST be tested.

### Property tests

- Use property-based testing for length, composition, cleavage, determinism,
  record count, normalization, and no-panic invariants.
- Generators MUST emphasize K, R, P, short peptides, repeated residues,
  ambiguity codes, and boundary positions rather than sampling all characters
  uniformly.
- Minimized failures MUST be persisted and promoted to named regressions when
  they expose meaningful behavior.

### Fuzzing

- Parser, digestion, generation, and scoring fuzz targets MUST have bounded
  inputs and resource use.
- Fuzz findings MUST be minimized, triaged, and added to the deterministic
  suite where applicable.
- A fuzz run that merely times out without a saved reproducer is not closure.

### Doctests and compile-fail tests

- Public examples MUST compile and run as doctests.
- A public error path SHOULD appear in at least one example.
- Compile-fail tests SHOULD be used only for intentional compile-time contracts,
  not as a reason to add type-state complexity.

### Miri, coverage, and mutation

- The Miri-compatible library suite MUST pass on the scheduled pinned nightly
  toolchain.
- Any unsafe exception makes focused Miri tests a merge gate.
- Coverage MUST identify untested behavior but MUST NOT be inflated with weak
  assertions.
- Critical scientific modules SHOULD meet the targets defined in
  [`TESTING_PLAN.md`](TESTING_PLAN.md).
- Mutation testing SHOULD demonstrate that changes to cleavage, mass, terminal
  preservation, scoring, collisions, and error propagation are detected.

## Documentation rules

- Public items MUST have Rustdoc that explains purpose, invariants, inputs,
  outputs, errors, determinism, and examples as relevant.
- The public library SHOULD enable missing-doc warnings and progress to denying
  them once the initial API is documented.
- Documentation MUST use correct proteomics terminology, including N- versus
  C-terminus and enzyme specificity.
- CLI help, README, behavior specification, code, and release notes MUST agree.
- Comments SHOULD explain why a decision or invariant exists. They SHOULD NOT
  narrate obvious syntax.
- A safety comment is mandatory for every unsafe block if an exception is ever
  approved.
- A Clippy allow comment MUST explain the local tradeoff.
- Examples MUST be small, deterministic, and executable where possible.
- Fixture provenance MUST include source, release, license, transformation,
  checksum, reference tool, command, and review metadata.

## Dependency and build rules

### Dependencies

- Prefer the standard library when it provides a clear, maintainable solution.
- A new dependency requires review of:
  - purpose and alternatives;
  - maintenance and release posture;
  - license;
  - transitive dependency impact;
  - MSRV;
  - security history;
  - effect on binary size and build time; and
  - determinism or scientific-output implications.
- Production dependencies MUST NOT be added solely for tests.
- Dev dependencies MUST still be pinned and reviewed for MSRV and supply-chain
  impact.
- Unused dependencies MUST be removed.
- `Cargo.lock` MUST be committed and reviewed.

### Features

- Feature flags SHOULD be additive.
- Features MUST NOT silently change scientific defaults.
- Every supported feature combination MUST compile; scientifically relevant
  combinations MUST be tested.
- Mutually exclusive scientific modes SHOULD use runtime enums unless separate
  builds have a demonstrated need.

### Workspaces and build scripts

- Keep the project a single package until a real separation of release or
  dependency concerns justifies a workspace.
- `build.rs` MUST NOT be added for version duplication or ordinary source
  generation that can be avoided.
- A build script requires deterministic inputs, rerun directives, cross-platform
  tests, and documentation of generated artifacts.
- Macros or generated code MUST NOT hide scientific constants or algorithms from
  ordinary review.

### Release profiles

- Release profile changes MUST be benchmarked and documented.
- Integer overflow, debug assertions, panic strategy, LTO, codegen units, and
  stripping choices MUST be considered for failure behavior and diagnostics.
- The release binary, Docker binary, and tested binary MUST derive from the same
  source revision and committed lockfile.

## Cross-platform rules

- Supported behavior MUST be tested on Linux, macOS, and Windows.
- Code MUST handle platform path separators through `Path`, not string
  concatenation.
- Line-ending behavior MUST be explicit and tested.
- Exact seeded output MUST be platform-independent under the reproducibility
  contract.
- Platform-specific modules require `cfg` isolation and tests on the affected
  platform.
- Cross-compilation MUST be added only for an actual release target and MUST
  include artifact smoke testing.
- Platform-dependent filesystem semantics, especially rename atomicity and file
  permissions, MUST be documented rather than assumed universal.

## Concurrency and parallelism rules

YARP is currently single-threaded. Concurrency is not an assumed improvement.

If parallelism is proposed:

- A profile MUST demonstrate a CPU-bound bottleneck that benefits from it.
- Output MUST remain deterministic and byte-identical for a fixed configuration
  regardless of thread count or scheduling.
- Peptide mapping MUST not depend on work order.
- Shared state and synchronization invariants MUST be documented.
- Memory growth, contention, task granularity, and ordered-output buffering MUST
  be benchmarked.
- Rayon, Crossbeam, channels, atomics, or a custom pool MUST be justified against
  a simpler scoped-thread or sequential design.
- Lock-free code requires a separate algorithm and memory-ordering review.
- Data-race and stress tests appropriate to the implementation MUST be added.

## Async rules

Async Rust is out of scope because YARP performs sequential local-file CPU work.
Do not add Tokio, async-std, futures, streams, `select!`, async traits, or an
executor without a concrete asynchronous I/O requirement and benchmark.

If async is ever approved:

- Executor selection MUST be explicit.
- Cancellation points and partial-output behavior MUST be documented.
- Dropping a future MUST not leave a supposedly complete output.
- Blocking digestion/scoring MUST not run on executor I/O threads.
- Backpressure and bounded buffering MUST be tested.
- Async trait workarounds and pinning MUST remain inside narrow abstractions.

## Macro rules

- Prefer functions, generics, and ordinary data over macros.
- Declarative macros MAY remove clear, repeated syntax but MUST preserve readable
  diagnostics and hygiene.
- Procedural, derive, attribute, or function-like macros require a concrete need
  that cannot be met clearly with normal Rust.
- Macro input errors MUST point to the caller's span with actionable messages.
- Procedural macros require `trybuild` or equivalent pass/compile-fail tests.
- `cargo expand` MAY be used during review, and generated code MUST remain
  understandable.
- Scientific algorithms and mass tables MUST NOT be concealed inside complex
  token generation.

## FFI rules

FFI is out of scope for the current project. If a C or other language API is
proposed:

- It requires a separate public API and ABI design.
- Ownership of every pointer, buffer, callback, and returned allocation MUST be
  documented in both languages.
- Panics MUST NOT cross the FFI boundary.
- Errors MUST be translated into an explicit stable representation.
- String encoding, lengths, alignment, nullability, threading, and callback
  lifetimes MUST be specified.
- Bindings and headers MUST be generated reproducibly with pinned bindgen or
  cbindgen versions where used.
- Cross-language tests, sanitizer/Miri coverage where applicable, and ABI
  compatibility policy are mandatory.

## Embedded, `no_std`, WebAssembly, and systems rules

- `no_std`, embedded, device-driver, DMA, interrupt, real-time, and power
  optimization patterns are out of scope.
- WebAssembly, wasm-bindgen, JavaScript interop, browser compatibility, and WASI
  are out of scope.
- Direct OS interfaces are out of scope unless the standard library cannot
  provide a required filesystem behavior.
- Adding any of these targets requires a separate requirements document,
  ownership/safety model, target-specific CI, performance targets, and revised
  applicability of these rules.

## CI and verification rules

### Pull-request gates

Every pull request that changes code MUST pass:

- formatting;
- pedantic Clippy with warnings denied;
- unit, integration, regression, property, and doctests appropriate to the
  change;
- documentation build;
- supported lockfile and MSRV checks;
- Linux CLI smoke tests; and
- any targeted benchmark, mutation, differential, or fixture validation
  required by the change.

### Scheduled gates

Scheduled CI SHOULD run:

- expanded property tests;
- fuzzing;
- Miri;
- line/region coverage;
- mutation testing;
- performance and peak-memory benchmarks;
- dependency security and license audit; and
- independent scientific differential validation.

### Release gates

A release MUST pass:

- all pull-request and scheduled checks;
- supported native packaged-binary smoke tests;
- Docker build and non-root/read-only-input smoke tests;
- representative-proteome scientific quality thresholds;
- deterministic output and version agreement checks;
- downstream search-workflow compatibility smoke test when implemented; and
- dependency, toolchain, fixture, and output provenance archival.

## Code review checklist

Every code review MUST answer the applicable questions below.

### Scientific behavior

- Which requirement or audit finding does the change address?
- Can it alter digestion, peptide composition, termini, scoring, collisions,
  normalization, randomness, headers, or record count?
- Are expected outputs independently derived?
- Does it preserve all approved invariants?
- Does it change a golden or representative-data metric, and was that change
  reviewed?

### Safety and errors

- Is all code safe Rust?
- Can any user input or I/O state reach a panic, unchecked index, overflow, or
  unreachable assertion?
- Are all fallible operations represented by contextual errors?
- Is recovery scientifically valid and observable?
- Are partial-output and cleanup semantics correct?

### Ownership and API design

- Is ownership clear at every boundary?
- Could an owned parameter be borrowed?
- Are clones and allocations necessary?
- Is public API surface minimal?
- Is a new trait, smart pointer, interior-mutability type, or advanced generic
  mechanism solving a present problem?
- Can invalid states be prevented more simply?

### Determinism and numeric behavior

- Can collection iteration order or task order alter output?
- Is RNG scope stable and documented?
- Are numeric units, rounding, tolerance, and overflow explicit?
- Are platform-dependent representations avoided?

### Performance and memory

- What is the algorithmic complexity?
- Is this path database-scale or candidate-inner-loop code?
- Is there benchmark/profile evidence for an optimization?
- Does retained memory have a bound?
- Were allocation and peak-memory effects measured when relevant?

### Tests and documentation

- Does a regression test fail without the fix?
- Are normal, boundary, malformed, and failure cases covered?
- Are properties or fuzzing appropriate?
- Are public docs and examples complete and correct?
- Do README, help, behavior spec, and code agree?

### Build and delivery

- Does a dependency or toolchain change affect MSRV, license, security, output,
  binary size, or build time?
- Does `Cargo.lock` contain an intentional diff?
- Are cross-platform and packaged-artifact paths covered?
- Are release versions and provenance consistent?

## Exception process

An exception to a MUST rule requires:

1. A written description of the rule being waived.
2. The concrete requirement that makes compliance impractical.
3. Alternatives considered.
4. Scientific, safety, performance, maintenance, and compatibility risks.
5. Tests or controls that mitigate those risks.
6. Scope and expiration or conditions for revisiting the exception.
7. Explicit maintainer approval.

Exceptions MUST be local. One approved exception does not establish a new
repository-wide default. If a rule is repeatedly inappropriate, change this
document through review rather than accumulating scattered exceptions.

## Required verification commands

The exact pinned tooling may evolve, but the repository SHOULD provide one
documented way to run each applicable command locally:

```text
cargo fmt --all -- --check
cargo clippy --all-targets --all-features -- -D warnings -W clippy::pedantic
cargo test --all-targets --all-features
cargo test --doc
cargo doc --no-deps
cargo llvm-cov
cargo +nightly miri test --lib
cargo bench
cargo mutants
cargo audit
cargo fuzz run <target>
```

Commands requiring a scheduled or specialized toolchain do not all need to run
on every local edit, but their required CI cadence is defined in
[`TESTING_PLAN.md`](TESTING_PLAN.md).

## Definition of compliant code

Code is compliant when:

- It implements an approved requirement and preserves scientific invariants.
- It uses safe, panic-free Rust for all user-controlled behavior.
- Ownership is clear, APIs are minimal, and advanced mechanisms are justified.
- Errors are typed, contextual, propagated, and tested.
- Output is deterministic under the documented contract.
- Numeric and mass semantics are explicit and independently verified.
- Formatting and pedantic Clippy pass without broad exceptions.
- Documentation and examples are complete and executable.
- Unit, integration, regression, property, and relevant advanced tests pass.
- Performance and memory claims are supported by measurements.
- Cross-platform, dependency, and release requirements are satisfied.
- Any exception is explicitly documented and approved.

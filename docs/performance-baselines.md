# Performance and memory baselines

Performance follows correctness. This policy supplements
[`TESTING_PLAN.md`](../TESTING_PLAN.md) and [`CODING_RULES.md`](../CODING_RULES.md);
it does not authorize a scientific-output change.

## Performance requirements

- **`YARP-PERF-001` — Linear digestion.** Trypsin digestion uses one linear
  traversal. Benchmarks cover 100 through 1,000,000 residues, multiple cleavage
  densities, and a no-cleavage protein. `REG-PERF-001` checks scaling shape;
  corrected output must remain identical to independent digestion fixtures.
- **`YARP-PERF-002` — Bounded shuffle state.** Correctness cannot depend on an
  unbounded database-wide peptide cache. Peak memory is measured against total
  residues, maximum record size, and unique-peptide count. Any optimization
  cache has a documented bound and identical cold/warm/evicted mappings.
  Strict duplicate-header detection deliberately retains one exact header per
  record; its separate bytes-per-header growth is measured and reported.
- **`YARP-PERF-003` — Reproducible measurement.** Each recorded result includes
  commit, dirty-state flag, toolchain, lockfile hash, OS/kernel, CPU, memory,
  power mode, benchmark command, dataset/fixture checksums, method, seed,
  attempts, algorithm versions, sample count, and raw result artifact.
- **`YARP-PERF-004` — Allocation evidence.** Fragment scoring and candidate
  generation track time and allocations per peptide/candidate. Removing maps,
  sets, or temporary buffers requires before/after evidence and unchanged
  `fragment-v1` results.
- **`YARP-PERF-005` — Pipeline I/O.** End-to-end measurements include throughput,
  proteins per second, time to first output, flush behavior, and peak RSS for
  reverse and shuffle. Stdout locking/buffering changes retain all injected
  writer-failure semantics.
- **`YARP-PERF-006` — Gate policy.** Pull-request benchmarks are informational
  unless run on a stable dedicated host. Enforceable thresholds are set only
  after repeated corrected measurements. A sustained 10–15% regression is a
  candidate review trigger, not a scientific constant or an automatic initial
  gate.

## Baseline status

No numeric baseline is approved from an ordinary development host. The audited
quadratic implementation is not an accepted threshold. The corrected linear
implementation and benchmark scaffold exist, but the first enforceable values
are recorded only after repeated measurements on the stable CI runner. The same
rule applies to header-index memory and allocation baselines.

| Baseline ID | Workload | Required metrics | Current status |
| --- | --- | --- | --- |
| `BASE-DIGEST-001` | Digestion scaling series | ns/residue, throughput, 10x scaling shape | Scaffold green; stable-runner baseline pending |
| `BASE-SHUFFLE-001` | 1/5/20 attempts, varied lengths | ns/candidate, allocations, score | Scaffold green; allocation baseline pending |
| `BASE-MEMORY-001` | Repeated/unique peptides and headers | peak RSS, bytes/header, retained state | Measurement job implemented; approval pending |
| `BASE-PIPELINE-001` | Pinned representative FASTA | MB/s, proteins/s, first output, peak RSS | Fixture/report implemented; human review pending |

## Recording and comparison

Commit only reviewed summaries and metadata; retain raw Criterion and memory
artifacts in CI/release storage. Compare medians and distributions on the same
stable runner. Investigate environmental changes before attributing a delta to
code. Every accepted optimization links the behavior requirements it preserves
and the benchmark IDs it improves.

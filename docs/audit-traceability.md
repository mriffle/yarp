# Audit traceability

This matrix maps every finding in [`AUDIT.md`](../AUDIT.md) to an approved
requirement, closure evidence, and the implementation phase in
[`TESTING_PLAN.md`](../TESTING_PLAN.md). A row closes only when its listed
verification is green and any required scientific or baseline review is
recorded.

## Current dispositions

- **Fixed with local green evidence:** `AUD-001`, `AUD-004`, `AUD-005`,
  `AUD-007`, `AUD-010`–`AUD-015`, `AUD-017`, `AUD-020`, `AUD-021`, `AUD-023`,
  and `AUD-024`.
- **Fixed to the approved scope; scientific review pending:** `AUD-002` uses
  constrained local distinctness plus explicit unavoidable counts while the
  report keeps database-global overlap informational; `AUD-003` implements the
  specified fixed-unit, series-aware scorer, but fixture sign-off remains
  human work.
- **Automation implemented; hosted execution pending:** `AUD-006`, `AUD-016`,
  `AUD-018`, and `AUD-022` have fast/scheduled/release workflows, but
  cross-platform, Docker/OpenMS, mutation, and release evidence exists only
  after those workflows complete.
- **Correction and measurement implemented; stable baseline pending:**
  `AUD-008`, `AUD-009`, and `AUD-019` have linear/cache-free implementations,
  Criterion and peak-RSS jobs, and invariant checks. Enforceable performance,
  memory, and allocation baselines still require repeated stable-runner review.

| Audit | Requirements | Required verification | Phase |
| --- | --- | --- | --- |
| `AUD-001` | `YARP-PROT-001..003`, `YARP-DECOY-001` | `REG-PROLINE-001..003`; redigestion property; curated differential digestion | 3–5 |
| `AUD-002` | `YARP-DECOY-002..004`, `YARP-IO-002` | `REG-SHUFFLE-000`, `REG-COLLISION-001..003`; short/low-complexity exhaustive cases; quality report | 3–5 |
| `AUD-003` | `YARP-SCORE-001..004`, `YARP-FIXTURE-005` | Manual b/y ion tables; tolerance and duplicate-occurrence tests; `REG-MASS-003`; independent scorer | 3–5 |
| `AUD-004` | `YARP-FASTA-002`, `YARP-SCORE-002`, `YARP-IO-003` | Alphabet matrix and `REG-MASS-001`; prove no zero-mass fallback or warning flood | 3–4 |
| `AUD-005` | `YARP-FASTA-001..005`, `YARP-IO-003` | FASTA matrix; `REG-FASTA-001..003`; parser properties/fuzz; successful-output reparse | 3, 4, 6 |
| `AUD-006` | `YARP-TEST-001..008`, `YARP-FIXTURE-001..006` | Meaningful unit/integration/regression/property suites; independent digestion and quality report; all CI tiers | 0–7 |
| `AUD-007` | `YARP-SCORE-003..004` | `REG-MASS-002`; injected-candidate selection; exhaustive short-peptide minima; early-stop benchmark if retained | 3–4, 6 |
| `AUD-008` | `YARP-PERF-001`, `YARP-TEST-002` | Identical curated digestion; `REG-PERF-001`; 100–1,000,000 residue scaling series | 3, 5–6 |
| `AUD-009` | `YARP-REPRO-001..003`, `YARP-PERF-002` | `REG-MEMORY-001`; unique-peptide memory series; cold/warm/evicted mapping equality | 3–4, 6 |
| `AUD-010` | `YARP-REPRO-001..004` | `REG-REPRO-001..002`; reorder/insert/delete/duplicate properties; cross-platform goldens | 3–4, 7 |
| `AUD-011` | `YARP-FASTA-003`, `YARP-FASTA-006`, `YARP-IO-002` | Absent/one/repeated/internal stop tests; reviewed normalization golden and summary count | 1, 3 |
| `AUD-012` | `YARP-IO-001`, `YARP-IO-003` | `REG-IO-001`; read-only native/non-root container input; Unicode/non-UTF path cases where supported | 1, 3, 7 |
| `AUD-013` | `YARP-FASTA-005`, `YARP-IO-003..004` | `REG-IO-002`; injected read/write/flush/broken-pipe failures at each boundary; no success summary | 1, 3 |
| `AUD-014` | `YARP-PROT-001..003` | One protease rule implementation; neighbor table and boundary tests; no stray K/R policy | 2–3 |
| `AUD-015` | `YARP-TEST-003..004` | Pre-refactor black-box goldens; `Cursor`/`Vec<u8>` pipeline; deterministic failing reader/writer; thin `main` | 1–3 |
| `AUD-016` | `YARP-TEST-006..008` | Branch-required meaningful fast suite; MSRV/current cross-platform matrix; scheduled/release jobs | 0, 7 |
| `AUD-017` | `YARP-CLI-001`, `YARP-DECOY-004`, `YARP-FASTA-004` | Direct parse/validation matrix, including directory, unreadable file, zero/large counts, prefix, irrelevant options | 3 |
| `AUD-018` | `YARP-CLI-002`, `YARP-REPRO-004`, `YARP-TEST-008` | Tag/package/binary/image/artifact version agreement and archived toolchain/lock provenance | 7 |
| `AUD-019` | `YARP-PERF-004`, `YARP-SCORE-001..004` | Criterion/allocation before-and-after results with exact fragment/candidate-selection equivalence | 6 |
| `AUD-020` | `YARP-PERF-005`, `YARP-IO-003..004`, `YARP-TEST-004` | Full-pipeline buffer benchmark plus writer/flush failure regressions | 2–3, 6 |
| `AUD-021` | `YARP-IO-001..003`, `YARP-TEST-006` | No dead parameter/unused dependency; injected diagnostic/log failure still reaches stderr; dependency gate | 2–3, 7 |
| `AUD-022` | `YARP-TEST-008..009` | Docker no-argument/help/non-root/read-only-input smoke; native/container output equality | 7 |
| `AUD-023` | `YARP-TEST-009`, `YARP-FASTA-003..006`, `YARP-DECOY-003`, `YARP-SCORE-001..004` | Documentation review against behavior/help; CI runs every runnable README command | 3, 7 |
| `AUD-024` | `YARP-CLI-002`, `YARP-TEST-009` | `cargo metadata`/package validation; license, repository, readme, description, MSRV, artifact-label agreement | 0, 7 |

The downstream search-workflow smoke test described by the testing plan is
additional release evidence. Per `YARP-TEST-008`, it remains conditional until
the pinned workflow, fixtures, and acceptance criteria exist.

# Fixture and oracle provenance

This document defines the evidence required by
[`TESTING_PLAN.md`](../TESTING_PLAN.md), [`CODING_RULES.md`](../CODING_RULES.md),
and [`behavior-spec.md`](behavior-spec.md). It does not claim that a fixture or
independent result has been reviewed until its manifest entry names that review.

## Provenance requirements

- **`YARP-FIXTURE-001` — Manifest.** Every committed fixture has a stable ID,
  path, SHA-256, kind (`synthetic`, `malformed`, `golden`, or `reference`),
  requirement/regression IDs, purpose, derivation, expected result, author,
  reviewer, and review date in `tests/fixtures/fixture-manifest.toml`.
- **`YARP-FIXTURE-002` — Synthetic evidence.** A synthetic scientific expected
  result is enumerated by hand, with residue purpose, peptide sequence,
  zero-based half-open coordinates, normalization, and target/decoy invariant.
  Production YARP output is not its derivation.
- **`YARP-FIXTURE-003` — External evidence.** A reference fixture records source
  database/release, accession list, retrieval date, license/attribution,
  original checksum, every transformation, committed checksum, and immutable
  source location. Tests never download mutable reference data.
- **`YARP-FIXTURE-004` — Independent oracle.** Differential digestion records
  the independent tool and version, environment/image digest, complete command,
  enzyme/specificity/missed-cleavage/length settings, input checksum, raw output
  checksum, transformation script checksum, and reviewed expected coordinates.
  OpenMS `ProteaseDigestion` is the initial oracle; disagreements are resolved
  as explicit specification decisions.
- **`YARP-FIXTURE-005` — Fragment masses.** Manual ion tables show residue sums,
  proton/water additions, integer rounding, ion series, occurrence identity,
  and tolerance decisions. Residue masses in `YARP-SCORE-002` are derived from
  documented elemental formulas and the
  [Unimod elemental mass table](https://www.unimod.org/masses.html), then checked
  by a reviewer independently of production constants.
- **`YARP-FIXTURE-006` — Golden governance.** Goldens are small, deterministic,
  and reviewed. Updates are manual and include a human-readable diff, reason,
  requirements, seed/parameters, algorithm versions, dependency versions, and
  scientific impact when sequences change. CI never regenerates goldens.

## Manifest example

```toml
[[fixture]]
id = "SYN-TRYPSIN-001"
path = "synthetic/trypsin-basic.fasta"
sha256 = "<64 lowercase hexadecimal characters>"
kind = "synthetic"
requirements = ["YARP-PROT-001"]
regressions = []
purpose = "Manually enumerate basic K/R cleavage and the proline exception"
derivation = "Hand-derived coordinates recorded in the paired expected file"
author = "<name>"
reviewer = "<different reviewer>"
review_date = "<YYYY-MM-DD>"
```

The manifest stores facts, not placeholders: replace every angle-bracketed
field before committing a real fixture. Generate a checksum with
`sha256sum <path>` (or an equivalent tool that emits the same SHA-256).

## Review boundaries

The author may run YARP for comparison but must derive expected scientific
results separately. The reviewer checks the raw input, derivation, expected
output, coordinates, checksums, and linked requirements. A sequence-changing
golden requires scientific review; a formatting-only fixture change still
requires provenance review.

## OpenMS differential environment

Scheduled and release qualification run OpenMS `Digestor` 3.4.1 from
`ghcr.io/openms/openms-executables:3.4.1`, pinned to OCI digest
`sha256:9ae518d8877de5943309950db8eeba56064fd3720743bd6b3f670bb886412e71`.
[`scripts/run_openms_validation.sh`](../scripts/run_openms_validation.sh) records
the complete configuration: Trypsin, full specificity, zero missed cleavages,
minimum length one, unlimited maximum length, and one thread. It compares the
duplicate-sensitive peptide multiset for UniProtKB P62805. Exact zero-based,
half-open coordinates are checked separately by the committed reference oracle
because `Digestor` FASTA output does not preserve unambiguous source
coordinates. Human review fields in the fixture manifest remain authoritative;
automation does not mark them reviewed.

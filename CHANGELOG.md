# Changelog

## Unreleased

This release intentionally changes scientific output and input validation. It
must not be published as an unreviewed patch release.

- Adds strict UTF-8 FASTA validation and a shared uppercase residue alphabet of
  the 20 canonical residues plus `U` and `O`; ambiguity codes and lowercase now
  fail instead of receiving silent fallback behavior.
- Defines one-terminal-`*` normalization and rejects malformed records,
  duplicate headers, and already-prefixed targets.
- Corrects tryptic digestion to linear time and makes constrained reverse and
  shuffle preserve KP/RP context, segment lengths, compositions, and cleavage
  boundaries.
- Reports unavoidable target-identical peptides and proteins; zero shuffle
  attempts are rejected and database-global overlaps are included in the
  scientific quality report.
- Replaces nominal untyped fragment sets with versioned `fragment-v1` b/y
  scoring using fixed microdalton masses and occurrence-aware 0.01-Da matching.
- Replaces database-order RNG state and an unbounded peptide cache with the
  peptide-local SHA-256/ChaCha8 `shuffle-v1` mapping. Seeded shuffle output is
  intentionally different from YARP 1.3.0.
- Makes persistent logging opt-in through `--log-file`; readable input no longer
  requires write access to its directory.
- Adds the library API, typed contextual errors, correctness/property/oracle
  tests, benchmarks, fuzzing, and qualified CI/release tiers.
- Pins `rand` 0.8.6 to resolve `RUSTSEC-2026-0097`; the `shuffle-v1` seeded
  goldens are byte-identical to the earlier 0.8.5 build.

Before release, maintainers must record human review of scientific fixtures,
approve representative-database quality thresholds, decide the next package
version, and review exact seeded-output golden changes.

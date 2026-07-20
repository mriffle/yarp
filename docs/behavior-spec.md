# YARP behavior specification

## Status and requirement identifiers

This document is the normative scientific and user-visible behavior contract
for YARP. It resolves the decisions required by
[`TESTING_PLAN.md`](../TESTING_PLAN.md) and is governed by
[`CODING_RULES.md`](../CODING_RULES.md). A requirement identifier is permanent;
an incompatible change receives a new identifier and algorithm version rather
than silently changing an existing requirement.

The first corrected seeded-shuffle contract is `shuffle-v1`; its fragment score
is `fragment-v1`.

## FASTA and sequence input

- **`YARP-FASTA-001` — Encoding and records.** Input MUST be valid UTF-8 FASTA.
  A record starts with `>` in column one followed by a header containing at
  least one non-whitespace character and has
  one or more nonempty sequence lines. An empty file, empty header, empty
  sequence, sequence before the first header, and a sequence-only file are
  errors. CRLF and LF are equivalent. Blank lines are ignored; lines beginning
  with `;` are errors rather than comments.
- **`YARP-FASTA-002` — Residue alphabet.** After terminal-stop handling, every
  residue MUST be one of the uppercase canonical amino-acid codes
  `ACDEFGHIKLMNPQRSTVWY` or `U`/`O`. Lowercase, ambiguity codes `B`, `J`, `X`,
  and `Z`, digits, punctuation, and whitespace in sequence lines are errors.
  Unsupported residues never acquire a fallback mass.
- **`YARP-FASTA-003` — Terminal stop.** A sequence MAY have one `*`, only as
  its final input character. YARP removes it before digestion and emits the
  normalized target without it. The normalized sequence must remain nonempty.
  Internal or repeated `*` characters are errors. The success summary reports
  the number of records normalized this way.
- **`YARP-FASTA-004` — Headers.** Header text after `>` is preserved exactly in
  target output. Exact duplicate headers are errors. A header beginning with
  the configured decoy prefix is an already-prefixed input error. The prefix
  MUST be nonempty and MUST NOT contain `>`, control characters, or whitespace.
- **`YARP-FASTA-005` — Validation boundary.** A complete record is decoded,
  structurally checked, and sequence-validated before any part of that record
  is emitted. Errors include line number and, when known, header and residue
  position. There is no arbitrary biological line-length limit; working memory
  grows with the largest record and with the exact duplicate-header index. The
  index stores one owned header per accepted record because rejecting duplicate
  headers without false positives requires database-wide state; peptide and
  sequence bodies are not retained across records.
- **`YARP-FASTA-006` — Output normalization.** Each normalized target is emitted
  first, followed immediately by its decoy. Output uses one header line and one
  unwrapped sequence line per record. The decoy header is `>` plus the configured
  prefix plus the preserved target header.

## Protease and rearrangement

- **`YARP-PROT-001` — Trypsin.** YARP implements fully specific trypsin with
  zero missed cleavages: cleave after `K` or `R` unless the following residue is
  `P`. A terminal `K` or `R` ends the final segment. This is the single rule used
  for digestion, rearrangement constraints, and decoy redigestion.
- **`YARP-PROT-002` — Boundary invariant.** Redigesting a generated decoy MUST
  produce the same ordered segment lengths as the normalized target. Each
  corresponding segment MUST retain the target segment's amino-acid multiset.
- **`YARP-PROT-003` — Protected context.** Every internal `KP` and `RP` pair is
  an indivisible rearrangement block. A cleavage-terminal `K` or `R` remains at
  its segment end. When a segment follows such a terminus, its rearrangement
  MUST NOT begin with `P`. Candidate acceptance verifies the complete boundary
  invariant; preserving only the last residue is insufficient.
- **`YARP-DECOY-001` — Method semantics.** Pseudo-reverse deterministically
  reverses the order of movable rearrangement blocks; pseudo-shuffle applies
  versioned random permutations to those blocks. Either method may apply a
  deterministic constraint correction, but MUST satisfy `YARP-PROT-002` and
  `YARP-PROT-003`. The correction order is part of the method algorithm version
  and exact seeded goldens.
- **`YARP-DECOY-002` — Local identity.** A corresponding zero-missed-cleavage
  decoy peptide segment MUST differ from its target whenever a distinct rearrangement
  satisfying the enzyme constraints exists. If none exists, YARP emits the
  unavoidable identical segment and counts it in the stderr summary. If a
  distinct rearrangement exists but configured candidate generation exhausts
  without finding one, generation fails explicitly.
- **`YARP-DECOY-003` — Collision scope.** Runtime prevention is local to the
  corresponding target segment. Database-global target/decoy peptide overlap,
  unchanged proteins, and decoy/decoy overlap are quality-report metrics, not
  candidate rejection rules. They MUST be reported by scientific validation;
  they do not require buffering the full database in the streaming generator.
- **`YARP-DECOY-004` — Attempts.** Shuffle mode requires
  `--num-shuffles >= 1`. Each generated candidate consumes one attempt,
  including an invariant-invalid or target-identical candidate. More attempts
  extend the same deterministic candidate stream; they do not restart it.

## Fragment scoring

- **`YARP-SCORE-001` — Ions.** For a peptide of length `n`, `fragment-v1`
  creates separately typed singly protonated `b_i` and `y_i` ions for cleavage
  positions `1..n-1`. The full precursor is excluded. A b-ion is the prefix
  residue sum plus one proton; a y-ion is the suffix residue sum plus water and
  one proton. b and y ions never match across series.
- **`YARP-SCORE-002` — Integer masses.** All arithmetic uses unsigned integer
  microdaltons. Source values are monoisotopic elemental masses rounded once to
  the nearest microdalton. Proton is `1_007_276` and water is `18_010_565`.

  | Residue | µDa | Residue | µDa | Residue | µDa |
  | --- | ---: | --- | ---: | --- | ---: |
  | A | 71_037_114 | G | 57_021_464 | M | 131_040_485 |
  | C | 103_009_185 | H | 137_058_912 | N | 114_042_927 |
  | D | 115_026_943 | I | 113_084_064 | O | 237_147_727 |
  | E | 129_042_593 | K | 128_094_963 | P | 97_052_764 |
  | F | 147_068_414 | L | 113_084_064 | Q | 128_058_578 |
  | R | 156_101_111 | T | 101_047_679 | W | 186_079_313 |
  | S | 87_032_028 | U | 150_953_633 | Y | 163_063_329 |
  | V | 99_068_414 | | | | |

- **`YARP-SCORE-003` — Matching.** Two ions match only when their series is the
  same and their absolute mass difference is at most `10_000` µDa (0.01 Da,
  inclusive). Matching is occurrence-aware and one-to-one: within each series,
  the score is the maximum-cardinality pairing under that tolerance. Equal
  masses are not deduplicated.
- **`YARP-SCORE-004` — Selection.** Candidate score is the total matched b- and
  y-ion occurrence count; lower is better. The first generated candidate wins
  a tie. No early stop is allowed unless its lower bound is proven for the exact
  peptide and constraints. Because attempt count does not affect seed
  derivation, increasing attempts cannot select a worse score.

The mass constants are derived from residue elemental compositions using the
[Unimod monoisotopic elemental values](https://www.unimod.org/masses.html).
Their review and independent-oracle rules are recorded in
[`fixture-provenance.md`](fixture-provenance.md).

## Reproducibility

- **`YARP-REPRO-001` — Random engine.** `shuffle-v1` uses ChaCha8 and a separate
  random stream for each normalized peptide and boundary-before context. Output
  is independent of FASTA record order, unrelated records, duplicate count,
  cache state, operating system, and architecture.
- **`YARP-REPRO-002` — Seed derivation.** The 32-byte ChaCha8 seed is the SHA-256
  digest of the following fields in order. Each field is preceded by its byte
  length as an unsigned 64-bit little-endian integer:

  1. ASCII domain `YARP-PER-PEPTIDE-SEED`;
  2. algorithm-version ASCII bytes (`shuffle-v1`);
  3. the user seed as exactly eight little-endian bytes;
  4. method ASCII bytes;
  5. protease ASCII bytes;
  6. scoring-version ASCII bytes (`fragment-v1`);
  7. one boundary-before byte (`0` or `1`); and
  8. normalized peptide ASCII bytes.

  Shuffle attempt count is deliberately excluded, so an `N`-attempt stream is
  a prefix of an `N+M`-attempt stream. No platform-default hash is permitted.
- **`YARP-REPRO-003` — Candidate order.** `shuffle-v1` uses a versioned
  Fisher-Yates permutation order driven by ChaCha8. Candidate enumeration,
  constraint correction, rejection, and first-candidate tie behavior are part
  of the exact output contract and are covered by cross-platform goldens.
- **`YARP-REPRO-004` — Versioned output.** The seeded algorithm and scoring
  versions appear in diagnostics and release validation. An RNG, hashing,
  shuffle, scoring, or constraint change that alters seeded output requires a
  new algorithm version, reviewed golden diff, and release note. A dependency
  upgrade is not exempt.

## CLI, diagnostics, and failure behavior

- **`YARP-IO-001` — Streams.** Stdout contains FASTA bytes only. Progress,
  warnings, errors, and the final summary go to stderr. A persistent log is
  disabled by default and may be requested only with an explicit path; input
  directory writability is never required.
- **`YARP-IO-002` — Summary.** Successful completion reports input/output
  record counts, terminal-stop normalizations, unavoidable identical segment
  and protein counts, method, seed when applicable, and algorithm/scoring
  versions. Variable paths and elapsed durations are asserted structurally,
  not as byte-exact goldens.
- **`YARP-IO-003` — Errors.** Invalid configuration, malformed FASTA,
  unsupported residues, generation exhaustion, input I/O, output I/O, and log
  I/O return contextual nonzero failures without panic. A requested log-sink
  failure does not suppress the stderr diagnostic.
- **`YARP-IO-004` — Streaming partial output.** Stdout operation is streaming
  and non-atomic. A later read, write, broken-pipe, or flush failure may leave
  complete earlier target/decoy pairs on stdout and may interrupt the current
  pair. YARP reports failure and never claims completion. Workflow callers MUST
  check the exit status and discard redirected output on failure.
- **`YARP-CLI-001` — Configuration validation.** Library-callable parsing and
  semantic validation return typed errors. Input must be a readable regular
  file and shuffle count must be positive. Seed and shuffle-count options are
  accepted in reverse mode but have no effect on reverse output. Help and
  version remain successful process-level exits.
- **`YARP-CLI-002` — Version source.** Package metadata is the single source of
  the program version. Binary, package, image, artifact, and release-tag
  versions must agree.

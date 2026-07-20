#!/usr/bin/env python3
"""Independent, deterministic scientific reference calculations for YARP.

This module intentionally uses only the Python standard library and shares no
code, dependencies, or generated tables with the Rust implementation.  Its
machine-readable output is suitable for checked-in fixtures and differential
CI comparisons.

Coordinates are zero-based and half-open.  Masses are integer microdaltons.
"""

from __future__ import annotations

import argparse
from collections import Counter
from dataclasses import dataclass
import hashlib
import json
from pathlib import Path
import sys
from typing import Iterable, Iterator, Sequence, TextIO
import unicodedata


ORACLE_VERSION = "1"
REPORT_SCHEMA_VERSION = "1"
ALPHABET_TEXT = "ACDEFGHIKLMNPQRSTVWYUO"
ALPHABET = frozenset(ALPHABET_TEXT)

# Monoisotopic residue masses rounded independently to the nearest microdalton.
# The source decimal values are recorded in the fixture provenance sidecars.
RESIDUE_MASS_UDA = {
    "A": 71_037_114,
    "C": 103_009_185,
    "D": 115_026_943,
    "E": 129_042_593,
    "F": 147_068_414,
    "G": 57_021_464,
    "H": 137_058_912,
    "I": 113_084_064,
    "K": 128_094_963,
    "L": 113_084_064,
    "M": 131_040_485,
    "N": 114_042_927,
    "O": 237_147_727,
    "P": 97_052_764,
    "Q": 128_058_578,
    "R": 156_101_111,
    "S": 87_032_028,
    "T": 101_047_679,
    "U": 150_953_633,
    "V": 99_068_414,
    "W": 186_079_313,
    "Y": 163_063_329,
}

PROTON_MASS_UDA = 1_007_276
WATER_MASS_UDA = 18_010_565
Y_ION_OFFSET_UDA = PROTON_MASS_UDA + WATER_MASS_UDA
DEFAULT_TOLERANCE_UDA = 10_000
MAX_ENUMERATED_MUTABLE_TOKENS = 9


class OracleError(ValueError):
    """An invalid input or unsupported oracle request."""


@dataclass(frozen=True)
class FastaRecord:
    """A strict FASTA record after approved terminal-stop normalization."""

    record_index: int
    header: str
    identifier: str
    sequence: str


@dataclass(frozen=True)
class Peptide:
    """A zero-missed-cleavage tryptic peptide with protein coordinates."""

    index: int
    start: int
    end: int
    sequence: str


@dataclass(frozen=True)
class Ion:
    """A singly protonated fragment-ion occurrence."""

    series: str
    ordinal: int
    start: int
    end: int
    mass_uda: int


@dataclass(frozen=True)
class IonMatch:
    """A one-to-one, within-series occurrence match."""

    target: Ion
    candidate: Ion


def _validate_sequence(sequence: str, *, context: str = "sequence") -> None:
    if not sequence:
        raise OracleError(f"{context} is empty")
    for offset, residue in enumerate(sequence):
        if residue not in ALPHABET:
            raise OracleError(
                f"{context} contains unsupported residue {residue!r} "
                f"at zero-based offset {offset}"
            )


def parse_fasta_bytes(
    contents: bytes, *, decoy_prefix: str = "DECOY_"
) -> list[FastaRecord]:
    """Parse strict UTF-8 FASTA and strip one optional terminal ``*``.

    Blank lines are ignored.  Empty headers/records, leading text, whitespace
    in sequence lines, lowercase residues, ambiguity codes, internal/multiple
    stops, exact duplicate headers, and already-prefixed headers are rejected.
    LF and CRLF inputs are accepted.  Header text is preserved.
    """

    try:
        text = contents.decode("utf-8", errors="strict")
    except UnicodeDecodeError as error:
        raise OracleError(
            f"input is not valid UTF-8 at byte offset {error.start}"
        ) from error

    if not text:
        raise OracleError("FASTA input is empty")

    if not decoy_prefix or any(
        character == ">"
        or character.isspace()
        or unicodedata.category(character) == "Cc"
        for character in decoy_prefix
    ):
        raise OracleError(
            "decoy prefix is empty or contains '>', whitespace, or control characters"
        )

    without_crlf = text.replace("\r\n", "")
    if "\r" in without_crlf:
        raise OracleError("FASTA input contains a bare carriage return")
    text = text.replace("\r\n", "\n")

    records: list[FastaRecord] = []
    seen_headers: set[str] = set()
    current_header: str | None = None
    sequence_lines: list[str] = []
    header_line_number = 0

    def finish_record() -> None:
        nonlocal current_header, sequence_lines
        if current_header is None:
            return
        raw_sequence = "".join(sequence_lines)
        if not raw_sequence:
            raise OracleError(
                f"FASTA record from line {header_line_number} has an empty sequence"
            )
        if raw_sequence.endswith("*"):
            raw_sequence = raw_sequence[:-1]
        if not raw_sequence:
            raise OracleError(
                f"FASTA record from line {header_line_number} is empty after "
                "terminal-stop normalization"
            )
        _validate_sequence(
            raw_sequence,
            context=f"FASTA record from line {header_line_number}",
        )
        identifier = current_header.split(maxsplit=1)[0]
        if current_header in seen_headers:
            raise OracleError(f"duplicate FASTA header {current_header!r}")
        if current_header.startswith(decoy_prefix):
            raise OracleError(
                f"FASTA header {current_header!r} already starts with decoy "
                f"prefix {decoy_prefix!r}"
            )
        seen_headers.add(current_header)
        records.append(
            FastaRecord(
                record_index=len(records),
                header=current_header,
                identifier=identifier,
                sequence=raw_sequence,
            )
        )
        current_header = None
        sequence_lines = []

    for line_number, line in enumerate(text.split("\n"), start=1):
        if not line:
            continue
        if line.startswith(">"):
            finish_record()
            current_header = line[1:]
            header_line_number = line_number
            if not current_header.strip():
                raise OracleError(f"empty FASTA header at line {line_number}")
            continue
        if current_header is None:
            raise OracleError(
                f"sequence text before the first FASTA header at line {line_number}"
            )
        if any(character.isspace() for character in line):
            raise OracleError(f"whitespace in sequence at FASTA line {line_number}")
        sequence_lines.append(line)

    finish_record()
    if not records:
        raise OracleError("FASTA input contains no records")
    return records


def read_fasta(
    path: Path, *, decoy_prefix: str = "DECOY_"
) -> tuple[bytes, list[FastaRecord]]:
    """Read and parse a FASTA file without implicit text normalization."""

    try:
        contents = path.read_bytes()
    except OSError as error:
        raise OracleError(f"cannot read {path}: {error}") from error
    return contents, parse_fasta_bytes(contents, decoy_prefix=decoy_prefix)


def digest_trypsin(sequence: str) -> list[Peptide]:
    """Digest with trypsin after K/R unless followed by P, with no missed sites."""

    if not sequence:
        return []
    _validate_sequence(sequence)
    peptides: list[Peptide] = []
    start = 0
    for offset, residue in enumerate(sequence):
        end = offset + 1
        is_cleavage = residue in "KR" and (
            end == len(sequence) or sequence[end] != "P"
        )
        if is_cleavage:
            peptides.append(
                Peptide(len(peptides), start, end, sequence[start:end])
            )
            start = end
    if start < len(sequence):
        peptides.append(
            Peptide(len(peptides), start, len(sequence), sequence[start:])
        )
    return peptides


def _rearrangement_blocks(peptide: str) -> list[str]:
    blocks: list[str] = []
    offset = 0
    while offset < len(peptide):
        if (
            peptide[offset] in "KR"
            and offset + 1 < len(peptide)
            and peptide[offset + 1] == "P"
        ):
            blocks.append(peptide[offset : offset + 2])
            offset += 2
        else:
            blocks.append(peptide[offset])
            offset += 1
    return blocks


def _unique_block_permutations(blocks: Sequence[str]) -> Iterator[tuple[str, ...]]:
    counts = Counter(blocks)
    ordered_blocks = sorted(counts)
    output = [""] * len(blocks)

    def visit(output_offset: int) -> Iterator[tuple[str, ...]]:
        if output_offset == len(output):
            yield tuple(output)
            return
        for block in ordered_blocks:
            if counts[block] == 0:
                continue
            counts[block] -= 1
            output[output_offset] = block
            yield from visit(output_offset + 1)
            counts[block] += 1

    yield from visit(0)


def constrained_permutations(
    peptide: str, *, boundary_before: bool = False
) -> list[str]:
    """Enumerate valid distinct token arrangements for a short digest segment.

    Existing internal KP/RP pairs are indivisible blocks.  A cleavage-terminal
    K/R remains fixed; all blocks in a nontryptic terminal segment are movable.
    A candidate is valid only when tryptic redigestion yields the candidate as
    one segment.  If ``boundary_before`` is true it must not begin with P,
    because that would suppress the preceding cleavage.  Duplicate block
    permutations are emitted once, in lexicographic order.  The original
    peptide is included.
    """

    _validate_sequence(peptide, context="peptide")
    if len(digest_trypsin(peptide)) != 1:
        raise OracleError("peptide contains an internal tryptic cleavage")
    if boundary_before and peptide.startswith("P"):
        raise OracleError("peptide suppresses the claimed preceding boundary")
    blocks = _rearrangement_blocks(peptide)
    terminal_block: str | None = None
    if peptide.endswith(("K", "R")):
        terminal_block = blocks.pop()
    if len(blocks) > MAX_ENUMERATED_MUTABLE_TOKENS:
        raise OracleError(
            "exhaustive enumeration is limited to "
            f"{MAX_ENUMERATED_MUTABLE_TOKENS} movable blocks"
        )
    candidates: set[str] = set()
    for block_permutation in _unique_block_permutations(blocks):
        candidate = "".join(block_permutation)
        if terminal_block is not None:
            candidate += terminal_block
        if boundary_before and candidate.startswith("P"):
            continue
        if len(digest_trypsin(candidate)) == 1:
            candidates.add(candidate)
    return sorted(candidates)


def fragment_ions(peptide: str) -> list[Ion]:
    """Return protonated b and water-plus-proton y ions for all internal cuts."""

    _validate_sequence(peptide, context="peptide")
    if len(peptide) < 2:
        return []

    ions: list[Ion] = []
    prefix_mass_uda = 0
    suffix_mass_uda = 0
    for ordinal in range(1, len(peptide)):
        prefix_mass_uda += RESIDUE_MASS_UDA[peptide[ordinal - 1]]
        suffix_mass_uda += RESIDUE_MASS_UDA[peptide[-ordinal]]
        ions.append(
            Ion(
                series="b",
                ordinal=ordinal,
                start=0,
                end=ordinal,
                mass_uda=prefix_mass_uda + PROTON_MASS_UDA,
            )
        )
        ions.append(
            Ion(
                series="y",
                ordinal=ordinal,
                start=len(peptide) - ordinal,
                end=len(peptide),
                mass_uda=suffix_mass_uda + Y_ION_OFFSET_UDA,
            )
        )
    return ions


def _match_series(
    target_ions: Iterable[Ion],
    candidate_ions: Iterable[Ion],
    tolerance_uda: int,
) -> list[IonMatch]:
    target_sorted = sorted(target_ions, key=lambda ion: (ion.mass_uda, ion.ordinal))
    candidate_sorted = sorted(
        candidate_ions, key=lambda ion: (ion.mass_uda, ion.ordinal)
    )
    matches: list[IonMatch] = []
    target_offset = 0
    candidate_offset = 0
    while (
        target_offset < len(target_sorted)
        and candidate_offset < len(candidate_sorted)
    ):
        target = target_sorted[target_offset]
        candidate = candidate_sorted[candidate_offset]
        delta_uda = candidate.mass_uda - target.mass_uda
        if delta_uda < -tolerance_uda:
            candidate_offset += 1
        elif delta_uda > tolerance_uda:
            target_offset += 1
        else:
            matches.append(IonMatch(target, candidate))
            target_offset += 1
            candidate_offset += 1
    return matches


def score_fragments(
    target_peptide: str,
    candidate_peptide: str,
    tolerance_uda: int = DEFAULT_TOLERANCE_UDA,
) -> dict[str, object]:
    """Count one-to-one ion occurrences within tolerance and within series."""

    if tolerance_uda < 0:
        raise OracleError("mass tolerance cannot be negative")
    target_ions = fragment_ions(target_peptide)
    candidate_ions = fragment_ions(candidate_peptide)
    matches_by_series: dict[str, list[IonMatch]] = {}
    for series in ("b", "y"):
        matches_by_series[series] = _match_series(
            (ion for ion in target_ions if ion.series == series),
            (ion for ion in candidate_ions if ion.series == series),
            tolerance_uda,
        )

    return {
        "target_peptide": target_peptide,
        "candidate_peptide": candidate_peptide,
        "tolerance_uda": tolerance_uda,
        "score": sum(len(matches) for matches in matches_by_series.values()),
        "series_scores": {
            series: len(matches) for series, matches in matches_by_series.items()
        },
        "matches": {
            series: [
                {
                    "target_ordinal": match.target.ordinal,
                    "target_mass_uda": match.target.mass_uda,
                    "candidate_ordinal": match.candidate.ordinal,
                    "candidate_mass_uda": match.candidate.mass_uda,
                    "delta_uda": (
                        match.candidate.mass_uda - match.target.mass_uda
                    ),
                }
                for match in matches
            ]
            for series, matches in matches_by_series.items()
        },
    }


def _mass_da(mass_uda: int) -> str:
    whole, fractional = divmod(mass_uda, 1_000_000)
    return f"{whole}.{fractional:06d}"


def _write_json(value: object, output: TextIO) -> None:
    json.dump(value, output, indent=2, sort_keys=True)
    output.write("\n")


def _ion_json(ion: Ion) -> dict[str, object]:
    return {
        "series": ion.series,
        "ordinal": ion.ordinal,
        "start": ion.start,
        "end": ion.end,
        "mass_uda": ion.mass_uda,
    }


def build_report(contents: bytes, records: Sequence[FastaRecord]) -> dict[str, object]:
    """Build the canonical differential report for strict FASTA records."""

    return {
        "schema_version": REPORT_SCHEMA_VERSION,
        "oracle_version": ORACLE_VERSION,
        "input_sha256": hashlib.sha256(contents).hexdigest(),
        "contract": {
            "alphabet": ALPHABET_TEXT,
            "coordinates": "zero-based-half-open",
            "protease": "trypsin; cleave after K/R unless followed by P",
            "missed_cleavages": 0,
            "mass_unit": "microdalton",
            "fragment_series": ["b+H+", "y+H2O+H+"],
            "fragment_version": "fragment-v1",
            "fragment_tolerance_uda": DEFAULT_TOLERANCE_UDA,
            "fragment_matching": "one-to-one occurrences within series",
        },
        "records": [
            {
                "record_index": record.record_index,
                "identifier": record.identifier,
                "header": record.header,
                "sequence": record.sequence,
                "peptides": [
                    {
                        "index": peptide.index,
                        "start": peptide.start,
                        "end": peptide.end,
                        "sequence": peptide.sequence,
                    }
                    for peptide in digest_trypsin(record.sequence)
                ],
            }
            for record in records
        ],
    }


def _command_fasta(arguments: argparse.Namespace) -> None:
    _, records = read_fasta(arguments.input, decoy_prefix=arguments.decoy_prefix)
    for record in records:
        print(f">{record.header}")
        print(record.sequence)


def _command_digest(arguments: argparse.Namespace) -> None:
    _, records = read_fasta(arguments.input, decoy_prefix=arguments.decoy_prefix)
    print("record_index\tidentifier\tpeptide_index\tstart\tend\tpeptide")
    for record in records:
        for peptide in digest_trypsin(record.sequence):
            print(
                f"{record.record_index}\t{record.identifier}\t{peptide.index}\t"
                f"{peptide.start}\t{peptide.end}\t{peptide.sequence}"
            )


def _command_permutations(arguments: argparse.Namespace) -> None:
    candidates = constrained_permutations(
        arguments.peptide, boundary_before=arguments.boundary_before
    )
    _write_json(
        {
            "peptide": arguments.peptide,
            "boundary_before": arguments.boundary_before,
            "fixed_terminal_cleavage": arguments.peptide.endswith(("K", "R")),
            "candidate_count": len(candidates),
            "distinct_candidate_exists": any(
                candidate != arguments.peptide for candidate in candidates
            ),
            "candidates": candidates,
        },
        sys.stdout,
    )


def _command_ions(arguments: argparse.Namespace) -> None:
    print("peptide\tseries\tordinal\tstart\tend\tmass_uda\tmass_da")
    for ion in fragment_ions(arguments.peptide):
        print(
            f"{arguments.peptide}\t{ion.series}\t{ion.ordinal}\t{ion.start}\t"
            f"{ion.end}\t{ion.mass_uda}\t{_mass_da(ion.mass_uda)}"
        )


def _command_masses(_arguments: argparse.Namespace) -> None:
    print("residue\tmass_uda\tmass_da")
    for residue in ALPHABET_TEXT:
        mass_uda = RESIDUE_MASS_UDA[residue]
        print(f"{residue}\t{mass_uda}\t{_mass_da(mass_uda)}")


def _command_score(arguments: argparse.Namespace) -> None:
    _write_json(
        score_fragments(
            arguments.target,
            arguments.candidate,
            tolerance_uda=arguments.tolerance_uda,
        ),
        sys.stdout,
    )


def _command_report(arguments: argparse.Namespace) -> None:
    contents, records = read_fasta(
        arguments.input, decoy_prefix=arguments.decoy_prefix
    )
    _write_json(build_report(contents, records), sys.stdout)


def _build_argument_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--version", action="version", version=ORACLE_VERSION)
    subparsers = parser.add_subparsers(dest="command", required=True)

    fasta_parser = subparsers.add_parser(
        "fasta", help="validate and emit normalized strict FASTA"
    )
    fasta_parser.add_argument("input", type=Path)
    fasta_parser.add_argument("--decoy-prefix", default="DECOY_")
    fasta_parser.set_defaults(handler=_command_fasta)

    digest_parser = subparsers.add_parser(
        "digest", help="emit zero-missed-cleavage tryptic peptides as TSV"
    )
    digest_parser.add_argument("input", type=Path)
    digest_parser.add_argument("--decoy-prefix", default="DECOY_")
    digest_parser.set_defaults(handler=_command_digest)

    permutation_parser = subparsers.add_parser(
        "permutations", help="enumerate valid short-peptide permutations"
    )
    permutation_parser.add_argument("peptide")
    permutation_parser.add_argument("--boundary-before", action="store_true")
    permutation_parser.set_defaults(handler=_command_permutations)

    ion_parser = subparsers.add_parser(
        "ions", help="emit protonated b/y fragment occurrences as TSV"
    )
    ion_parser.add_argument("peptide")
    ion_parser.set_defaults(handler=_command_ions)

    mass_parser = subparsers.add_parser(
        "masses", help="emit the fixed monoisotopic residue mass table as TSV"
    )
    mass_parser.set_defaults(handler=_command_masses)

    score_parser = subparsers.add_parser(
        "score", help="score shared b/y ion occurrences as JSON"
    )
    score_parser.add_argument("target")
    score_parser.add_argument("candidate")
    score_parser.add_argument(
        "--tolerance-uda", type=int, default=DEFAULT_TOLERANCE_UDA
    )
    score_parser.set_defaults(handler=_command_score)

    report_parser = subparsers.add_parser(
        "report", help="emit a canonical differential FASTA report as JSON"
    )
    report_parser.add_argument("input", type=Path)
    report_parser.add_argument("--decoy-prefix", default="DECOY_")
    report_parser.set_defaults(handler=_command_report)
    return parser


def main(arguments: Sequence[str] | None = None) -> int:
    """Run the command-line oracle and return a process exit status."""

    parser = _build_argument_parser()
    parsed_arguments = parser.parse_args(arguments)
    try:
        parsed_arguments.handler(parsed_arguments)
    except OracleError as error:
        print(f"reference_oracle: {error}", file=sys.stderr)
        return 2
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

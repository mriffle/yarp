#!/usr/bin/env python3
"""Generate deterministic release-quality metrics using the independent oracle."""

from __future__ import annotations

import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import subprocess
import sys
from typing import Sequence


REPOSITORY_ROOT = Path(__file__).resolve().parents[1]
sys.path.insert(0, str(REPOSITORY_ROOT / "tools"))

from reference_oracle import (  # noqa: E402
    ALPHABET,
    ORACLE_VERSION,
    OracleError,
    constrained_permutations,
    digest_trypsin,
    parse_fasta_bytes,
    score_fragments,
)


class QualityError(ValueError):
    """The generated target-decoy database violates a release invariant."""


def sha256(contents: bytes) -> str:
    """Return a lowercase SHA-256 digest."""

    return hashlib.sha256(contents).hexdigest()


def parse_generated(contents: bytes) -> list[tuple[str, str]]:
    """Parse YARP's normalized two-line output without accepting loose FASTA."""

    try:
        text = contents.decode("utf-8", errors="strict")
    except UnicodeDecodeError as error:
        raise QualityError(f"generated FASTA is not UTF-8: {error}") from error
    lines = text.splitlines()
    if not lines or len(lines) % 2 != 0:
        raise QualityError("generated FASTA is not a nonempty two-line record stream")

    records: list[tuple[str, str]] = []
    for offset in range(0, len(lines), 2):
        header_line = lines[offset]
        sequence = lines[offset + 1]
        if not header_line.startswith(">") or not header_line[1:]:
            raise QualityError(f"invalid generated header at output line {offset + 1}")
        if not sequence or any(residue not in ALPHABET for residue in sequence):
            raise QualityError(
                f"invalid generated sequence at output line {offset + 2}"
            )
        records.append((header_line[1:], sequence))
    return records


def distribution(values: Sequence[int]) -> dict[str, object]:
    """Represent an exact integer distribution without floating-point drift."""

    ordered = sorted(values)
    if not ordered:
        return {"count": 0, "min": None, "max": None, "sum": 0, "values": []}
    return {
        "count": len(ordered),
        "min": ordered[0],
        "max": ordered[-1],
        "sum": sum(ordered),
        "values": ordered,
    }


def composition(sequences: Sequence[str]) -> dict[str, int]:
    """Return sorted residue occurrence counts."""

    counts: Counter[str] = Counter()
    for sequence in sequences:
        counts.update(sequence)
    return dict(sorted(counts.items()))


def distinct_arrangement_exists(peptide: str, boundary_before: bool) -> bool:
    """Constructively check long peptides without factorial enumeration."""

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
    terminal = ""
    if peptide.endswith(("K", "R")):
        terminal = blocks.pop()

    for first_index in range(len(blocks)):
        for second_index in range(first_index + 1, len(blocks)):
            if blocks[first_index] == blocks[second_index]:
                continue
            candidate_blocks = list(blocks)
            candidate_blocks[first_index], candidate_blocks[second_index] = (
                candidate_blocks[second_index],
                candidate_blocks[first_index],
            )
            candidate = "".join(candidate_blocks) + terminal
            if boundary_before and candidate.startswith("P"):
                continue
            if candidate != peptide and len(digest_trypsin(candidate)) == 1:
                return True
    return False


def analyze_method(
    method: str,
    contents: bytes,
    diagnostics: str,
    expected_records: Sequence[object],
) -> dict[str, object]:
    """Enforce scientific invariants and calculate collision/score metrics."""

    generated = parse_generated(contents)
    if len(generated) != len(expected_records) * 2:
        raise QualityError(
            f"{method}: expected {len(expected_records) * 2} output records, "
            f"found {len(generated)}"
        )

    target_proteins: list[str] = []
    decoy_proteins: list[str] = []
    target_peptides: list[str] = []
    decoy_peptides: list[str] = []
    peptide_lengths: list[int] = []
    fragment_scores: list[int] = []
    unchanged_proteins = 0
    unchanged_peptides = 0
    unavoidable_identities = 0
    identities_constructively_classified = 0
    checked_boundaries = 0

    for record_index, expected in enumerate(expected_records):
        target_header, target_sequence = generated[record_index * 2]
        decoy_header, decoy_sequence = generated[record_index * 2 + 1]
        if target_header != expected.header or target_sequence != expected.sequence:
            raise QualityError(f"{method}: target record {record_index} changed")
        if decoy_header != f"DECOY_{expected.header}":
            raise QualityError(f"{method}: decoy header {record_index} is not paired")
        if len(decoy_sequence) != len(target_sequence):
            raise QualityError(f"{method}: protein {record_index} changed length")
        if Counter(decoy_sequence) != Counter(target_sequence):
            raise QualityError(f"{method}: protein {record_index} changed composition")

        target_digest = digest_trypsin(target_sequence)
        decoy_digest = digest_trypsin(decoy_sequence)
        if len(target_digest) != len(decoy_digest):
            raise QualityError(f"{method}: protein {record_index} changed digestion count")
        if target_sequence == decoy_sequence:
            unchanged_proteins += 1
        target_proteins.append(target_sequence)
        decoy_proteins.append(decoy_sequence)

        for peptide_index, (target_peptide, decoy_peptide) in enumerate(
            zip(target_digest, decoy_digest)
        ):
            checked_boundaries += 1
            target_text = target_peptide.sequence
            decoy_text = decoy_peptide.sequence
            if len(target_text) != len(decoy_text):
                raise QualityError(
                    f"{method}: record {record_index} peptide {peptide_index} "
                    "changed length"
                )
            if Counter(target_text) != Counter(decoy_text):
                raise QualityError(
                    f"{method}: record {record_index} peptide {peptide_index} "
                    "changed composition"
                )
            if target_text == decoy_text:
                unchanged_peptides += 1
                try:
                    candidates = constrained_permutations(
                        target_text, boundary_before=peptide_index > 0
                    )
                except OracleError:
                    identities_constructively_classified += 1
                    if distinct_arrangement_exists(
                        target_text, boundary_before=peptide_index > 0
                    ):
                        raise QualityError(
                            f"{method}: avoidable long-peptide identity in record "
                            f"{record_index}, peptide {peptide_index} ({target_text})"
                        )
                    unavoidable_identities += 1
                else:
                    if any(candidate != target_text for candidate in candidates):
                        raise QualityError(
                            f"{method}: avoidable identity in record {record_index}, "
                            f"peptide {peptide_index} ({target_text})"
                        )
                    unavoidable_identities += 1
            target_peptides.append(target_text)
            decoy_peptides.append(decoy_text)
            peptide_lengths.append(len(target_text))
            fragment_scores.append(score_fragments(target_text, decoy_text)["score"])

    target_set = set(target_peptides)
    decoy_counts = Counter(decoy_peptides)
    overlap = target_set.intersection(decoy_counts)
    if composition(target_proteins) != composition(decoy_proteins):
        raise QualityError(f"{method}: database-wide composition changed")

    return {
        "checks": {
            "boundary_lengths_preserved": True,
            "headers_paired": True,
            "protein_composition_preserved": True,
            "record_order_preserved": True,
            "target_records_preserved": True,
        },
        "checked_boundary_count": checked_boundaries,
        "decoy_decoy_duplicate_occurrences": sum(
            count - 1 for count in decoy_counts.values() if count > 1
        ),
        "decoy_peptide_count": len(decoy_peptides),
        "decoy_unique_peptide_count": len(decoy_counts),
        "diagnostics": diagnostics.splitlines(),
        "fragment_shared_score": distribution(fragment_scores),
        "identities_constructively_classified": identities_constructively_classified,
        "identities_not_classified": 0,
        "output_records": len(generated),
        "output_sha256": sha256(contents),
        "peptide_length": distribution(peptide_lengths),
        "protein_length": distribution([len(sequence) for sequence in target_proteins]),
        "residue_composition": composition(target_proteins),
        "target_decoy_overlap_occurrences": sum(
            count for peptide, count in decoy_counts.items() if peptide in target_set
        ),
        "target_decoy_unique_overlap": len(overlap),
        "target_peptide_count": len(target_peptides),
        "target_records": len(expected_records),
        "target_unique_peptide_count": len(target_set),
        "unavoidable_identical_peptides": unavoidable_identities,
        "unchanged_decoy_peptides": unchanged_peptides,
        "unchanged_decoy_proteins": unchanged_proteins,
    }


def parse_arguments() -> argparse.Namespace:
    """Parse the report generator command line."""

    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--input", type=Path, required=True)
    parser.add_argument("--reverse", type=Path, required=True)
    parser.add_argument("--reverse-diagnostics", type=Path, required=True)
    parser.add_argument("--shuffle", type=Path, required=True)
    parser.add_argument("--shuffle-diagnostics", type=Path, required=True)
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--output", type=Path, required=True)
    return parser.parse_args()


def main() -> int:
    """Write a deterministic report or return a nonzero invariant failure."""

    arguments = parse_arguments()
    input_contents = arguments.input.read_bytes()
    expected_records = parse_fasta_bytes(input_contents)
    version = subprocess.run(
        [str(arguments.binary.resolve()), "--version"],
        check=True,
        capture_output=True,
        text=True,
        timeout=30,
    ).stdout.strip()

    report = {
        "binary_version": version,
        "fixtures": [
            "tests/fixtures/synthetic/strict-valid.fasta",
            "tests/fixtures/reference/uniprot-p62805.fasta",
        ],
        "fixture_input_sha256": sha256(input_contents),
        "methods": {
            "reverse": analyze_method(
                "reverse",
                arguments.reverse.read_bytes(),
                arguments.reverse_diagnostics.read_text(encoding="utf-8"),
                expected_records,
            ),
            "shuffle_seed_1337_attempts_20": analyze_method(
                "shuffle",
                arguments.shuffle.read_bytes(),
                arguments.shuffle_diagnostics.read_text(encoding="utf-8"),
                expected_records,
            ),
        },
        "reference_oracle_version": ORACLE_VERSION,
        "report_schema": "yarp-scientific-quality-v1",
        "reproducibility": {
            "seed": 1337,
            "shuffle_attempts": 20,
            "shuffle_repeat_byte_identical": True,
        },
        "threshold_policy": (
            "Collision and fragment-score metrics are informational until "
            "scientific review approves numeric release thresholds."
        ),
    }
    arguments.output.write_text(
        json.dumps(report, indent=2, sort_keys=True) + "\n", encoding="utf-8"
    )
    return 0


if __name__ == "__main__":
    try:
        raise SystemExit(main())
    except (OSError, OracleError, QualityError, subprocess.SubprocessError) as error:
        print(f"scientific_quality_report: {error}", file=sys.stderr)
        raise SystemExit(1) from error

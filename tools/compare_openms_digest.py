#!/usr/bin/env python3
"""Compare an OpenMS Digestor FASTA with a reviewed YARP peptide table.

OpenMS FASTA output contains peptide sequences but no unambiguous source
coordinates. Coordinate validation therefore remains the responsibility of
the independent reference oracle; this comparison supplies a second,
independently implemented digestion engine for the peptide multiset.
"""

from __future__ import annotations

import argparse
from collections import Counter
import csv
from pathlib import Path
import sys


class ComparisonError(ValueError):
    """Raised when an input is malformed or the peptide multisets disagree."""


def read_fasta_sequences(path: Path) -> list[str]:
    """Read non-empty FASTA records without interpreting their identifiers."""
    sequences: list[str] = []
    current: list[str] | None = None

    try:
        lines = path.read_text(encoding="utf-8").splitlines()
    except (OSError, UnicodeError) as error:
        raise ComparisonError(f"cannot read OpenMS FASTA {path}: {error}") from error

    for line_number, raw_line in enumerate(lines, start=1):
        line = raw_line.strip()
        if not line:
            continue
        if line.startswith(">"):
            if len(line) == 1:
                raise ComparisonError(
                    f"empty OpenMS FASTA header at line {line_number}"
                )
            if current is not None:
                if not current:
                    raise ComparisonError(
                        f"OpenMS FASTA record before line {line_number} is empty"
                    )
                sequences.append("".join(current))
            current = []
        elif current is None:
            raise ComparisonError(
                f"OpenMS FASTA sequence precedes its first header at line {line_number}"
            )
        else:
            current.append(line)

    if current is None:
        raise ComparisonError("OpenMS FASTA contains no records")
    if not current:
        raise ComparisonError("final OpenMS FASTA record is empty")
    sequences.append("".join(current))
    return sequences


def read_expected_peptides(path: Path) -> list[str]:
    """Read the peptide column from the reviewed oracle TSV."""
    try:
        with path.open(encoding="utf-8", newline="") as handle:
            reader = csv.DictReader(handle, delimiter="\t")
            if reader.fieldnames is None or "peptide" not in reader.fieldnames:
                raise ComparisonError(
                    f"expected TSV {path} does not contain a peptide column"
                )
            peptides = [row["peptide"] for row in reader]
    except OSError as error:
        raise ComparisonError(f"cannot read expected TSV {path}: {error}") from error

    if not peptides or any(not peptide for peptide in peptides):
        raise ComparisonError(f"expected TSV {path} contains an empty peptide set")
    return peptides


def compare(openms_fasta: Path, expected_tsv: Path) -> int:
    """Return the number of peptides, or raise on a multiset disagreement."""
    observed = Counter(read_fasta_sequences(openms_fasta))
    expected = Counter(read_expected_peptides(expected_tsv))
    if observed != expected:
        missing = sorted((expected - observed).elements())
        unexpected = sorted((observed - expected).elements())
        raise ComparisonError(
            "OpenMS peptide multiset disagrees with the reviewed oracle: "
            f"missing={missing}, unexpected={unexpected}"
        )
    return sum(observed.values())


def parse_args() -> argparse.Namespace:
    """Parse command-line arguments."""
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("openms_fasta", type=Path)
    parser.add_argument("expected_tsv", type=Path)
    return parser.parse_args()


def main() -> int:
    """Run the comparison CLI."""
    args = parse_args()
    try:
        peptide_count = compare(args.openms_fasta, args.expected_tsv)
    except ComparisonError as error:
        print(f"OpenMS differential validation failed: {error}", file=sys.stderr)
        return 1
    print(f"OpenMS differential validation passed: {peptide_count} peptides")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

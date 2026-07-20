"""Standard-library self-tests for the independent YARP reference oracle."""

from pathlib import Path
import unittest

from reference_oracle import (
    ALPHABET,
    DEFAULT_TOLERANCE_UDA,
    Ion,
    OracleError,
    RESIDUE_MASS_UDA,
    _match_series,
    constrained_permutations,
    digest_trypsin,
    fragment_ions,
    parse_fasta_bytes,
    score_fragments,
)


FIXTURES = Path(__file__).parents[1] / "tests" / "fixtures"


class FastaTests(unittest.TestCase):
    def test_normalizes_terminal_stop_and_ignores_blank_lines(self) -> None:
        records = parse_fasta_bytes(b"\n>protein description\r\n\r\nACUO*\r\n")
        self.assertEqual(records[0].header, "protein description")
        self.assertEqual(records[0].sequence, "ACUO")

    def test_malformed_fixtures_are_rejected(self) -> None:
        for path in sorted((FIXTURES / "synthetic").glob("invalid-*.fasta")):
            with self.subTest(path=path.name):
                with self.assertRaises(OracleError):
                    parse_fasta_bytes(path.read_bytes())


class DigestionTests(unittest.TestCase):
    def test_trypsin_coordinates_and_proline_exception(self) -> None:
        peptides = digest_trypsin("AKRPQK")
        self.assertEqual(
            [(peptide.start, peptide.end, peptide.sequence) for peptide in peptides],
            [(0, 2, "AK"), (2, 6, "RPQK")],
        )


class PermutationTests(unittest.TestCase):
    def test_protected_pair_is_an_indivisible_block(self) -> None:
        self.assertEqual(constrained_permutations("RPAK"), ["ARPK", "RPAK"])

    def test_nontryptic_terminal_block_is_movable(self) -> None:
        self.assertEqual(constrained_permutations("RPP"), ["PRP", "RPP"])
        self.assertEqual(
            constrained_permutations("RPP", boundary_before=True), ["RPP"]
        )

    def test_reports_when_no_distinct_candidate_exists(self) -> None:
        self.assertEqual(constrained_permutations("RPK"), ["RPK"])


class FragmentTests(unittest.TestCase):
    def test_mass_table_covers_exactly_the_accepted_alphabet(self) -> None:
        self.assertEqual(set(RESIDUE_MASS_UDA), set(ALPHABET))
        self.assertEqual(RESIDUE_MASS_UDA["I"], RESIDUE_MASS_UDA["L"])

    def test_gak_ions_use_separate_protonated_series(self) -> None:
        self.assertEqual(
            [
                (ion.series, ion.ordinal, ion.mass_uda)
                for ion in fragment_ions("GAK")
            ],
            [
                ("b", 1, 58_028_740),
                ("y", 1, 147_112_804),
                ("b", 2, 129_065_854),
                ("y", 2, 218_149_918),
            ],
        )

    def test_score_never_matches_across_series(self) -> None:
        result = score_fragments("GAK", "AGK")
        self.assertEqual(result["score"], 2)
        self.assertEqual(result["series_scores"], {"b": 1, "y": 1})

        cross_series_only = score_fragments("AAM", "GYA")
        self.assertEqual(cross_series_only["score"], 0)

    def test_matching_is_inclusive_and_occurrence_aware(self) -> None:
        target = [
            Ion("b", 1, 0, 1, 1_000_000),
            Ion("b", 2, 0, 2, 1_000_000),
        ]
        candidate = [
            Ion("b", 1, 0, 1, 1_000_000 + DEFAULT_TOLERANCE_UDA),
            Ion("b", 2, 0, 2, 1_000_000 + DEFAULT_TOLERANCE_UDA),
        ]
        self.assertEqual(
            len(_match_series(target, candidate, DEFAULT_TOLERANCE_UDA)), 2
        )


if __name__ == "__main__":
    unittest.main()

"""Tests for the OpenMS Digestor output comparator."""

from pathlib import Path
import tempfile
import unittest

from compare_openms_digest import ComparisonError, compare


class OpenMsComparisonTests(unittest.TestCase):
    def test_compares_multisets_not_headers_or_wrapping(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            observed = root / "observed.fasta"
            expected = root / "expected.tsv"
            observed.write_text(">generated-2\nPEP\nTIDE\n>generated-1\nAK\n")
            expected.write_text("peptide\tstart\nAK\t0\nPEPTIDE\t2\n")
            self.assertEqual(compare(observed, expected), 2)

    def test_reports_duplicate_sensitive_difference(self) -> None:
        with tempfile.TemporaryDirectory() as directory:
            root = Path(directory)
            observed = root / "observed.fasta"
            expected = root / "expected.tsv"
            observed.write_text(">one\nAK\n")
            expected.write_text("peptide\nAK\nAK\n")
            with self.assertRaises(ComparisonError):
                compare(observed, expected)


if __name__ == "__main__":
    unittest.main()

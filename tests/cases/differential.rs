use proptest::prelude::*;
use yarp::{digest_sequence, Protease};

use crate::common::{reference_tryptic_segments, valid_sequence_strategy};

type ExpectedPeptide<'a> = (usize, usize, &'a str);
type DigestCase<'a> = (&'a str, &'a [ExpectedPeptide<'a>]);

#[test]
fn manually_enumerated_tryptic_examples_have_exact_coordinates() {
    let cases: &[DigestCase<'_>] = &[
        ("", &[]),
        ("ACDE", &[(0, 4, "ACDE")]),
        ("K", &[(0, 1, "K")]),
        ("R", &[(0, 1, "R")]),
        ("KQ", &[(0, 1, "K"), (1, 2, "Q")]),
        ("RPQK", &[(0, 4, "RPQK")]),
        ("MKRK", &[(0, 2, "MK"), (2, 3, "R"), (3, 4, "K")]),
        ("AKPAAR", &[(0, 6, "AKPAAR")]),
        ("PKR", &[(0, 2, "PK"), (2, 3, "R")]),
    ];
    for (sequence, expected) in cases {
        let actual: Vec<_> = digest_sequence(sequence, Protease::Trypsin)
            .iter()
            .map(|peptide| (peptide.start, peptide.end, peptide.sequence))
            .collect();
        assert_eq!(&actual, expected, "unexpected digest for {sequence}");
    }
}

#[test]
fn curated_fixture_agrees_with_independent_reviewed_digest_rows() {
    let fasta = include_str!("../fixtures/synthetic/strict-valid.fasta");
    let expected = include_str!("../fixtures/reference/strict-valid.digest.expected.tsv");
    let records = parse_simple_fixture(fasta);
    let mut actual_rows = Vec::new();
    for (record_index, (identifier, sequence)) in records.iter().enumerate() {
        for (peptide_index, peptide) in digest_sequence(sequence, Protease::Trypsin)
            .iter()
            .enumerate()
        {
            actual_rows.push(format!(
                "{record_index}\t{identifier}\t{peptide_index}\t{}\t{}\t{}",
                peptide.start, peptide.end, peptide.sequence
            ));
        }
    }
    let expected_rows: Vec<_> = expected.lines().skip(1).collect();
    assert_eq!(actual_rows, expected_rows);
}

#[test]
fn long_sparse_and_dense_inputs_cover_every_residue_once() {
    for sequence in ["A".repeat(100_000), "KR".repeat(50_000)] {
        let peptides = digest_sequence(&sequence, Protease::Trypsin);
        let total_length: usize = peptides.iter().map(|peptide| peptide.sequence.len()).sum();
        assert_eq!(total_length, sequence.len());
        assert_eq!(peptides.first().map(|peptide| peptide.start), Some(0));
        assert_eq!(
            peptides.last().map(|peptide| peptide.end),
            Some(sequence.len())
        );
        for neighbors in peptides.windows(2) {
            assert_eq!(neighbors[0].end, neighbors[1].start);
        }
    }
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(256))]

    #[test]
    fn production_digest_matches_a_small_independent_rule(
        sequence in valid_sequence_strategy(512),
    ) {
        let expected = reference_tryptic_segments(&sequence);
        let actual = digest_sequence(&sequence, Protease::Trypsin);
        prop_assert_eq!(actual.len(), expected.len());
        let mut expected_start = 0;
        for (peptide, expected_sequence) in actual.iter().zip(expected) {
            prop_assert_eq!(peptide.sequence, expected_sequence);
            prop_assert_eq!(peptide.start, expected_start);
            expected_start += expected_sequence.len();
            prop_assert_eq!(peptide.end, expected_start);
        }
        prop_assert_eq!(expected_start, sequence.len());
    }
}

fn parse_simple_fixture(contents: &str) -> Vec<(String, String)> {
    let mut records = Vec::new();
    let mut current_header: Option<String> = None;
    let mut current_sequence = String::new();
    for line in contents.lines() {
        if let Some(header) = line.strip_prefix('>') {
            let identifier = header
                .split_whitespace()
                .next()
                .unwrap_or(header)
                .to_owned();
            if let Some(previous) = current_header.replace(identifier) {
                if current_sequence.ends_with('*') {
                    current_sequence.pop();
                }
                records.push((previous, std::mem::take(&mut current_sequence)));
            }
        } else {
            current_sequence.push_str(line);
        }
    }
    if let Some(header) = current_header {
        if current_sequence.ends_with('*') {
            current_sequence.pop();
        }
        records.push((header, current_sequence));
    }
    records
}

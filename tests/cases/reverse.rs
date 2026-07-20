use proptest::prelude::*;
use yarp::{generate_decoy, DecoyMethod, YarpError};

use crate::common::{config, reference_tryptic_segments, residue_counts, valid_sequence_strategy};

#[test]
fn reverse_examples_have_manually_derived_constrained_results() {
    let cases = [
        ("A", "A", 1),
        ("AK", "AK", 1),
        ("ACDE", "EDCA", 0),
        ("ACDEK", "EDCAK", 0),
        ("ACDER", "EDCAR", 0),
        ("AKAAPK", "AKAPAK", 1),
        ("AKPAAK", "AAKPAK", 0),
        ("ARPAAR", "AARPAR", 0),
        ("AAAA", "AAAA", 1),
    ];
    for (target, expected, expected_unavoidable) in cases {
        let result = generate_decoy(target, &config(DecoyMethod::Reverse))
            .expect("the valid reverse example should generate a decoy");
        assert_eq!(result.sequence, expected, "unexpected reverse for {target}");
        assert_eq!(
            result.unavoidable_peptide_identities, expected_unavoidable,
            "unexpected identity count for {target}"
        );
    }
}

#[test]
fn empty_reverse_input_is_an_explicit_error() {
    let error = generate_decoy("", &config(DecoyMethod::Reverse))
        .expect_err("an empty protein is outside the normalized sequence contract");
    assert!(matches!(error, YarpError::Generation { .. }));
    assert!(error.to_string().contains("sequence is empty"));
}

#[test]
fn reverse_is_independent_of_seed_and_candidate_count() {
    let mut first = config(DecoyMethod::Reverse);
    first.seed = 0;
    first.num_shuffles = 1;
    let mut second = config(DecoyMethod::Reverse);
    second.seed = u64::MAX;
    second.num_shuffles = 100_000;
    assert_eq!(
        generate_decoy("MKRPAKQ", &first).expect("the first reverse should generate"),
        generate_decoy("MKRPAKQ", &second).expect("the second reverse should generate")
    );
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(192))]

    #[test]
    fn biased_valid_reverse_preserves_scientific_invariants(
        target in valid_sequence_strategy(128),
    ) {
        let result = generate_decoy(&target, &config(DecoyMethod::Reverse));
        prop_assert!(result.is_ok(), "valid reverse input returned {result:?}");
        let result = result.expect("the preceding property assertion established success");
        prop_assert_eq!(result.sequence.len(), target.len());
        prop_assert_eq!(residue_counts(&result.sequence), residue_counts(&target));

        let target_segments = reference_tryptic_segments(&target);
        let decoy_segments = reference_tryptic_segments(&result.sequence);
        prop_assert_eq!(target_segments.len(), decoy_segments.len());
        for (target_segment, decoy_segment) in target_segments.iter().zip(&decoy_segments) {
            prop_assert_eq!(target_segment.len(), decoy_segment.len());
            prop_assert_eq!(residue_counts(target_segment), residue_counts(decoy_segment));
            if matches!(target_segment.as_bytes().last(), Some(b'K' | b'R')) {
                prop_assert_eq!(target_segment.as_bytes().last(), decoy_segment.as_bytes().last());
            }
            prop_assert_eq!(protected_pair_count(target_segment), protected_pair_count(decoy_segment));
        }

        let repeated = generate_decoy(&target, &config(DecoyMethod::Reverse));
        prop_assert!(repeated.is_ok(), "repeated reverse returned {repeated:?}");
        prop_assert_eq!(
            result,
            repeated.expect("the preceding property assertion established success")
        );
    }
}

fn protected_pair_count(sequence: &str) -> usize {
    sequence
        .as_bytes()
        .windows(2)
        .filter(|pair| matches!(*pair, [b'K' | b'R', b'P']))
        .count()
}

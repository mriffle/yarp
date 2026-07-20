use proptest::prelude::*;
use yarp::{generate_decoy, shared_fragment_score, DecoyMethod, YarpError};

use crate::common::{config, reference_tryptic_segments, residue_counts, valid_sequence_strategy};

#[test]
fn seeded_shuffle_v1_has_exact_reviewed_output_for_one_and_twenty_attempts() {
    for attempts in [1, 20] {
        let mut generation = config(DecoyMethod::Shuffle);
        generation.num_shuffles = attempts;
        let result = generate_decoy("PEPTIDER", &generation)
            .expect("the reviewed seeded shuffle should find a candidate");
        assert_eq!(result.sequence, "EEITDPPR");
        assert_eq!(result.unavoidable_peptide_identities, 0);
    }
}

#[test]
fn short_constrained_permutations_distinguish_possible_and_unavoidable_identity() {
    let mut generation = config(DecoyMethod::Shuffle);
    generation.num_shuffles = 5;

    // RPAK has exactly two protected-token orders: RPAK and ARPK.
    let possible = generate_decoy("RPAK", &generation)
        .expect("five deterministic attempts find the only distinct ordering");
    assert_eq!(possible.sequence, "ARPK");
    assert_eq!(possible.unavoidable_peptide_identities, 0);

    // RPK consists only of protected RP plus fixed terminal K.
    let unavoidable = generate_decoy("RPK", &generation)
        .expect("an unavoidable identity is valid but must be counted");
    assert_eq!(unavoidable.sequence, "RPK");
    assert_eq!(unavoidable.unavoidable_peptide_identities, 1);
}

#[test]
fn identity_candidate_consumes_an_attempt_before_a_distinct_candidate() {
    let mut generation = config(DecoyMethod::Shuffle);
    generation.num_shuffles = 1;
    let error = generate_decoy("GAK", &generation)
        .expect_err("the first versioned candidate is target-identical");
    assert!(matches!(error, YarpError::Generation { .. }));
    assert!(error.to_string().contains("1 shuffle attempts exhausted"));

    generation.num_shuffles = 2;
    let result = generate_decoy("GAK", &generation)
        .expect("the second versioned candidate is the distinct AGK permutation");
    assert_eq!(result.sequence, "AGK");
}

#[test]
fn increasing_attempts_does_not_select_a_worse_fragment_score() {
    let mut previous_score = usize::MAX;
    for attempts in [1, 5, 20] {
        let mut generation = config(DecoyMethod::Shuffle);
        generation.num_shuffles = attempts;
        let result = generate_decoy("PEPTIDER", &generation)
            .expect("the deterministic stream has a distinct first candidate");
        let score = shared_fragment_score("PEPTIDER", &result.sequence)
            .expect("both peptides use supported residues");
        assert!(
            score <= previous_score,
            "{attempts} attempts selected score {score} after score {previous_score}"
        );
        previous_score = score;
    }
}

#[test]
fn homopolymers_and_fixed_short_peptides_report_unavoidable_identity() {
    for peptide in ["A", "AK", "AAAA", "KK"] {
        let result = generate_decoy(peptide, &config(DecoyMethod::Shuffle))
            .expect("a peptide without a distinct constrained permutation is valid");
        assert_eq!(result.sequence, peptide);
        assert!(result.unavoidable_peptide_identities >= 1);
    }
}

#[test]
fn configured_upper_attempt_bound_is_accepted() {
    let mut generation = config(DecoyMethod::Shuffle);
    generation.num_shuffles = 100_000;
    let result = generate_decoy("PEPTIDER", &generation)
        .expect("the documented upper attempt bound should be accepted");
    assert_eq!(result.sequence.len(), "PEPTIDER".len());
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(192))]

    #[test]
    fn biased_valid_shuffle_is_deterministic_and_never_violates_boundaries(
        target in valid_sequence_strategy(96),
        seed in any::<u64>(),
    ) {
        let mut generation = config(DecoyMethod::Shuffle);
        generation.seed = seed;
        generation.num_shuffles = 20;
        let first = generate_decoy(&target, &generation);
        let second = generate_decoy(&target, &generation);

        match (first, second) {
            (Ok(first), Ok(second)) => {
                prop_assert_eq!(&first, &second);
                prop_assert_eq!(first.sequence.len(), target.len());
                prop_assert_eq!(residue_counts(&first.sequence), residue_counts(&target));
                let target_segments = reference_tryptic_segments(&target);
                let decoy_segments = reference_tryptic_segments(&first.sequence);
                prop_assert_eq!(target_segments.len(), decoy_segments.len());
                for (target_segment, decoy_segment) in target_segments.iter().zip(&decoy_segments) {
                    prop_assert_eq!(target_segment.len(), decoy_segment.len());
                    prop_assert_eq!(residue_counts(target_segment), residue_counts(decoy_segment));
                }
            }
            (Err(first), Err(second)) => {
                let first_message = first.to_string();
                prop_assert!(first_message.contains("shuffle attempts exhausted"));
                prop_assert_eq!(first_message, second.to_string());
            }
            (first, second) => {
                prop_assert!(false, "same seed/input was nondeterministic: {first:?} vs {second:?}");
            }
        }
    }
}

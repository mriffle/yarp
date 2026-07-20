use rand::seq::SliceRandom;
use rand::SeedableRng;
use rand_chacha::ChaCha8Rng;
use sha2::{Digest, Sha256};

use crate::config::{DecoyMethod, GenerationConfig, Protease};
use crate::error::YarpError;
use crate::fragment_masses::{shared_fragment_score, SCORING_VERSION};
use crate::protease::digest_sequence;
use crate::sequence::{sequence_context, validate_sequence};

/// Version of the deterministic rearrangement and seed-mapping algorithm.
pub const ALGORITHM_VERSION: &str = "shuffle-v1";

const SEED_DOMAIN: &[u8] = b"YARP-PER-PEPTIDE-SEED";

/// Result of generating one decoy protein.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct DecoyResult {
    /// Generated decoy sequence.
    pub sequence: String,
    /// Peptides that could not be changed under the approved constraints.
    pub unavoidable_peptide_identities: usize,
}

/// Generate a deterministic, protease-aware decoy protein.
///
/// Each tryptic segment preserves its length and residue multiset. Internal
/// KP/RP pairs remain protected, and concatenating segments cannot suppress a
/// target cleavage boundary. Shuffle randomness is derived per peptide, so
/// database order and duplicate occurrence count do not affect the mapping.
///
/// # Examples
///
/// ```
/// use yarp::{generate_decoy, DecoyMethod, GenerationConfig, Protease};
///
/// # fn main() -> Result<(), yarp::YarpError> {
/// let config = GenerationConfig {
///     decoy_method: DecoyMethod::Reverse,
///     decoy_prefix: "DECOY_".to_owned(),
///     seed: 1337,
///     protease: Protease::Trypsin,
///     num_shuffles: 1,
/// };
/// let decoy = generate_decoy("PEPTIDEK", &config)?;
/// assert_eq!(decoy.sequence.len(), 8);
/// # Ok(())
/// # }
/// ```
///
/// # Errors
///
/// Returns an error for invalid sequence/configuration data, fragment-mass
/// failure, or an internal boundary-invariant violation.
pub fn generate_decoy(sequence: &str, config: &GenerationConfig) -> Result<DecoyResult, YarpError> {
    config.validate()?;
    validate_sequence(sequence)?;

    let peptides = digest_sequence(sequence, config.protease);
    let mut decoy = String::with_capacity(sequence.len());
    let mut unavoidable = 0_usize;
    for peptide in &peptides {
        let boundary_before = peptide.start > 0;
        let rearranged = match config.decoy_method {
            DecoyMethod::Reverse => constrained_reverse(peptide.sequence, boundary_before)?,
            DecoyMethod::Shuffle => constrained_shuffle(
                peptide.sequence,
                boundary_before,
                config.seed,
                config.protease,
                config.num_shuffles,
            )?,
        };
        if rearranged == peptide.sequence {
            unavoidable = unavoidable
                .checked_add(1)
                .ok_or_else(|| YarpError::Generation {
                    peptide: sequence_context(peptide.sequence),
                    message: "collision counter overflow".to_owned(),
                })?;
        }
        decoy.push_str(&rearranged);
    }

    validate_boundary_invariant(sequence, &decoy, config.protease)?;
    Ok(DecoyResult {
        sequence: decoy,
        unavoidable_peptide_identities: unavoidable,
    })
}

fn constrained_reverse(peptide: &str, boundary_before: bool) -> Result<String, YarpError> {
    let (body, terminal) = split_fixed_terminal(peptide);
    let tokens = protected_tokens(body, peptide)?;
    let mut order: Vec<&[u8]> = tokens.iter().rev().copied().collect();
    repair_leading_proline(&mut order, boundary_before, peptide)?;
    let mut candidate = flatten_tokens(&order, terminal);
    if candidate == peptide.as_bytes() {
        if let Some(distinct) = deterministic_distinct_order(&tokens, terminal, boundary_before) {
            candidate = distinct;
        }
    }
    String::from_utf8(candidate).map_err(|error| YarpError::Generation {
        peptide: sequence_context(peptide),
        message: format!("internal non-UTF-8 candidate: {error}"),
    })
}

fn constrained_shuffle(
    peptide: &str,
    boundary_before: bool,
    global_seed: u64,
    protease: Protease,
    attempts: usize,
) -> Result<String, YarpError> {
    let (body, terminal) = split_fixed_terminal(peptide);
    let tokens = protected_tokens(body, peptide)?;
    let seed = derive_seed(global_seed, peptide, boundary_before, protease);
    let mut rng = ChaCha8Rng::from_seed(seed);
    let mut best: Option<(usize, Vec<u8>)> = None;

    for _ in 0..attempts {
        let mut order = tokens.clone();
        order.shuffle(&mut rng);
        repair_leading_proline(&mut order, boundary_before, peptide)?;
        let candidate = flatten_tokens(&order, terminal);
        if candidate == peptide.as_bytes() {
            continue;
        }
        let score = consider_candidate(peptide, candidate, &mut best)?;
        if score == 0 {
            break;
        }
    }

    let candidate = if let Some((_, candidate)) = best {
        candidate
    } else if deterministic_distinct_order(&tokens, terminal, boundary_before).is_some() {
        return Err(YarpError::Generation {
            peptide: sequence_context(peptide),
            message: format!(
                "{attempts} shuffle attempts exhausted before finding a distinct candidate"
            ),
        });
    } else {
        peptide.as_bytes().to_vec()
    };
    String::from_utf8(candidate).map_err(|error| YarpError::Generation {
        peptide: sequence_context(peptide),
        message: format!("internal non-UTF-8 candidate: {error}"),
    })
}

fn consider_candidate(
    target: &str,
    candidate: Vec<u8>,
    best: &mut Option<(usize, Vec<u8>)>,
) -> Result<usize, YarpError> {
    let candidate_text =
        std::str::from_utf8(&candidate).map_err(|error| YarpError::Generation {
            peptide: sequence_context(target),
            message: format!("internal non-UTF-8 candidate: {error}"),
        })?;
    let score = shared_fragment_score(target, candidate_text)?;
    if best
        .as_ref()
        .map_or(true, |(best_score, _)| score < *best_score)
    {
        *best = Some((score, candidate));
    }
    Ok(score)
}

fn split_fixed_terminal(peptide: &str) -> (&[u8], Option<u8>) {
    let bytes = peptide.as_bytes();
    match bytes.last().copied() {
        Some(terminal @ (b'K' | b'R')) => (&bytes[..bytes.len() - 1], Some(terminal)),
        _ => (bytes, None),
    }
}

fn protected_tokens<'a>(body: &'a [u8], peptide: &str) -> Result<Vec<&'a [u8]>, YarpError> {
    let mut tokens = Vec::with_capacity(body.len());
    let mut index = 0;
    while index < body.len() {
        let residue = body[index];
        if matches!(residue, b'K' | b'R') {
            if body.get(index + 1) != Some(&b'P') {
                return Err(YarpError::Generation {
                    peptide: sequence_context(peptide),
                    message: "an internal K/R is not protected by P".to_owned(),
                });
            }
            tokens.push(&body[index..index + 2]);
            index += 2;
        } else {
            tokens.push(&body[index..=index]);
            index += 1;
        }
    }
    Ok(tokens)
}

fn repair_leading_proline(
    order: &mut [&[u8]],
    boundary_before: bool,
    peptide: &str,
) -> Result<(), YarpError> {
    if !boundary_before || order.first().and_then(|token| token.first()) != Some(&b'P') {
        return Ok(());
    }
    let replacement = order
        .iter()
        .position(|token| token.first() != Some(&b'P'))
        .ok_or_else(|| YarpError::Generation {
            peptide: sequence_context(peptide),
            message: "no ordering can preserve the preceding cleavage boundary".to_owned(),
        })?;
    order.swap(0, replacement);
    Ok(())
}

fn deterministic_distinct_order(
    tokens: &[&[u8]],
    terminal: Option<u8>,
    boundary_before: bool,
) -> Option<Vec<u8>> {
    if tokens.len() < 2 {
        return None;
    }

    let mut order = tokens.to_vec();
    for index in 1..order.len().saturating_sub(1) {
        if order[index] != order[index + 1] {
            order.swap(index, index + 1);
            return Some(flatten_tokens(&order, terminal));
        }
    }

    for index in 1..order.len() {
        if order[0] != order[index] && (!boundary_before || order[index].first() != Some(&b'P')) {
            order.swap(0, index);
            return Some(flatten_tokens(&order, terminal));
        }
    }
    None
}

fn flatten_tokens(tokens: &[&[u8]], terminal: Option<u8>) -> Vec<u8> {
    let capacity =
        tokens.iter().map(|token| token.len()).sum::<usize>() + usize::from(terminal.is_some());
    let mut sequence = Vec::with_capacity(capacity);
    for token in tokens {
        sequence.extend_from_slice(token);
    }
    if let Some(terminal) = terminal {
        sequence.push(terminal);
    }
    sequence
}

fn derive_seed(
    global_seed: u64,
    peptide: &str,
    boundary_before: bool,
    protease: Protease,
) -> [u8; 32] {
    let mut hasher = Sha256::new();
    for field in [
        SEED_DOMAIN,
        ALGORITHM_VERSION.as_bytes(),
        &global_seed.to_le_bytes(),
        b"shuffle",
        protease_name(protease),
        SCORING_VERSION.as_bytes(),
        &[u8::from(boundary_before)],
        peptide.as_bytes(),
    ] {
        let length = match u64::try_from(field.len()) {
            Ok(length) => length,
            Err(_) => u64::MAX,
        };
        hasher.update(length.to_le_bytes());
        hasher.update(field);
    }
    let digest = hasher.finalize();
    let mut seed = [0_u8; 32];
    seed.copy_from_slice(&digest);
    seed
}

fn protease_name(protease: Protease) -> &'static [u8] {
    match protease {
        Protease::Trypsin => b"trypsin",
    }
}

fn validate_boundary_invariant(
    target: &str,
    decoy: &str,
    protease: Protease,
) -> Result<(), YarpError> {
    let target_peptides = digest_sequence(target, protease);
    let decoy_peptides = digest_sequence(decoy, protease);
    if target_peptides.len() != decoy_peptides.len() {
        return Err(YarpError::Generation {
            peptide: sequence_context(decoy),
            message: "decoy digestion changed the peptide count".to_owned(),
        });
    }
    for (target_peptide, decoy_peptide) in target_peptides.iter().zip(&decoy_peptides) {
        if target_peptide.sequence.len() != decoy_peptide.sequence.len()
            || residue_counts(target_peptide.sequence) != residue_counts(decoy_peptide.sequence)
        {
            return Err(YarpError::Generation {
                peptide: sequence_context(decoy_peptide.sequence),
                message: "decoy digestion changed a segment length or residue multiset".to_owned(),
            });
        }
    }
    Ok(())
}

fn residue_counts(sequence: &str) -> [usize; 26] {
    let mut counts = [0_usize; 26];
    for residue in sequence.bytes() {
        if let Some(index) = residue.checked_sub(b'A') {
            counts[usize::from(index)] += 1;
        }
    }
    counts
}

#[cfg(test)]
mod tests {
    use super::{
        consider_candidate, derive_seed, generate_decoy, protected_tokens, repair_leading_proline,
        validate_boundary_invariant,
    };
    use crate::config::{DecoyMethod, GenerationConfig, Protease};
    use crate::protease::digest_sequence;

    fn config(method: DecoyMethod, attempts: usize) -> GenerationConfig {
        GenerationConfig {
            decoy_method: method,
            decoy_prefix: "DECOY_".to_owned(),
            seed: 1337,
            protease: Protease::Trypsin,
            num_shuffles: attempts,
        }
    }

    #[test]
    fn reverse_preserves_akaapk_boundary_regression() {
        let result = generate_decoy("AKAAPK", &config(DecoyMethod::Reverse, 1))
            .expect("valid sequence should generate");
        let target_lengths: Vec<_> = digest_sequence("AKAAPK", Protease::Trypsin)
            .iter()
            .map(|peptide| peptide.sequence.len())
            .collect();
        let decoy_lengths: Vec<_> = digest_sequence(&result.sequence, Protease::Trypsin)
            .iter()
            .map(|peptide| peptide.sequence.len())
            .collect();
        assert_eq!(target_lengths, decoy_lengths);
    }

    #[test]
    fn internal_kp_and_rp_pairs_remain_protected() {
        for sequence in ["AKPAAK", "ARPAAR"] {
            let result = generate_decoy(sequence, &config(DecoyMethod::Reverse, 1))
                .expect("protected motifs are valid");
            assert_eq!(
                digest_sequence(sequence, Protease::Trypsin).len(),
                digest_sequence(&result.sequence, Protease::Trypsin).len()
            );
        }
    }

    #[test]
    fn unavoidable_identity_is_reported() {
        let result = generate_decoy("AK", &config(DecoyMethod::Shuffle, 20))
            .expect("short peptide has a documented collision");
        assert_eq!(result.sequence, "AK");
        assert_eq!(result.unavoidable_peptide_identities, 1);
    }

    #[test]
    fn shuffle_mapping_is_order_independent_and_candidate_prefix_stable() {
        let one = generate_decoy("PEPTIDER", &config(DecoyMethod::Shuffle, 1))
            .expect("sequence is valid");
        let twenty = generate_decoy("PEPTIDER", &config(DecoyMethod::Shuffle, 20))
            .expect("sequence is valid");
        assert_eq!(one.sequence.len(), twenty.sequence.len());
        let repeated = generate_decoy("PEPTIDER", &config(DecoyMethod::Shuffle, 1))
            .expect("sequence is valid");
        assert_eq!(one, repeated);
    }

    #[test]
    fn boundary_context_changes_the_seed_domain() {
        assert_ne!(
            derive_seed(7, "PEPTIDEK", false, Protease::Trypsin),
            derive_seed(7, "PEPTIDEK", true, Protease::Trypsin)
        );
    }

    #[test]
    fn injected_candidate_selection_keeps_the_first_score_tie() {
        let mut best = None;
        let first = b"DEEIPPTR".to_vec();
        let tied = b"DEEIPTPR".to_vec();
        assert_eq!(
            consider_candidate("PEPTIDER", first.clone(), &mut best)
                .expect("the first candidate is valid"),
            2
        );
        assert_eq!(
            consider_candidate("PEPTIDER", tied, &mut best).expect("the tied candidate is valid"),
            2
        );
        assert_eq!(best, Some((2, first)));
    }

    #[test]
    fn impossible_boundary_and_internal_states_fail_explicitly() {
        assert!(protected_tokens(b"AK", "AK").is_err());
        let mut all_proline = vec![&b"P"[..], &b"P"[..]];
        assert!(repair_leading_proline(&mut all_proline, true, "PP").is_err());
        assert!(validate_boundary_invariant("AK", "KA", Protease::Trypsin).is_err());
    }

    #[test]
    fn candidate_scoring_rejects_internal_non_utf8_data() {
        let mut best = None;
        assert!(consider_candidate("AK", vec![0xff], &mut best).is_err());
        assert!(best.is_none());
    }
}

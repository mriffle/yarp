use crate::error::YarpError;
use crate::sequence::{sequence_context, validate_sequence};

/// Fragment-ion scoring model version embedded in deterministic seed derivation.
pub const SCORING_VERSION: &str = "fragment-v1";

/// Matching tolerance of 0.01 Da expressed in integer microdaltons.
pub const MASS_TOLERANCE_MICRO_DA: u64 = 10_000;

const PROTON_MICRO_DA: u64 = 1_007_276;
const WATER_MICRO_DA: u64 = 18_010_565;

/// Separately typed singly charged b- and y-ion masses in integer microdaltons.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct FragmentIons {
    /// N-terminal b-ion masses, excluding the full-length precursor.
    pub b_ions_micro_da: Vec<u64>,
    /// C-terminal y-ion masses, excluding the full-length precursor.
    pub y_ions_micro_da: Vec<u64>,
}

/// Return the approved monoisotopic residue mass in integer microdaltons.
#[must_use]
pub fn residue_mass_micro_da(residue: u8) -> Option<u64> {
    match residue {
        b'A' => Some(71_037_114),
        b'R' => Some(156_101_111),
        b'N' => Some(114_042_927),
        b'D' => Some(115_026_943),
        b'C' => Some(103_009_185),
        b'E' => Some(129_042_593),
        b'Q' => Some(128_058_578),
        b'G' => Some(57_021_464),
        b'H' => Some(137_058_912),
        b'I' | b'L' => Some(113_084_064),
        b'K' => Some(128_094_963),
        b'M' => Some(131_040_485),
        b'F' => Some(147_068_414),
        b'P' => Some(97_052_764),
        b'S' => Some(87_032_028),
        b'T' => Some(101_047_679),
        b'W' => Some(186_079_313),
        b'Y' => Some(163_063_329),
        b'V' => Some(99_068_414),
        b'U' => Some(150_953_633),
        b'O' => Some(237_147_727),
        _ => None,
    }
}

/// Calculate singly protonated b and y ions for an unmodified peptide.
///
/// Full-length precursor ions are excluded. The calculation is deterministic
/// because all masses use fixed integer microdaltons.
///
/// # Examples
///
/// ```
/// # fn main() -> Result<(), yarp::YarpError> {
/// let ions = yarp::fragment_ions("GA")?;
/// assert_eq!(ions.b_ions_micro_da, [58_028_740]);
/// assert_eq!(ions.y_ions_micro_da, [90_054_955]);
/// # Ok(())
/// # }
/// ```
///
/// # Errors
///
/// Returns an error for an empty/unsupported sequence or checked mass overflow.
pub fn fragment_ions(peptide: &str) -> Result<FragmentIons, YarpError> {
    validate_sequence(peptide)?;
    let bytes = peptide.as_bytes();
    let capacity = bytes.len().saturating_sub(1);
    let mut b_ions = Vec::with_capacity(capacity);
    let mut prefix_mass = 0_u64;
    for &residue in bytes.iter().take(capacity) {
        prefix_mass = add_residue_mass(prefix_mass, residue, peptide)?;
        b_ions.push(prefix_mass.checked_add(PROTON_MICRO_DA).ok_or_else(|| {
            YarpError::MassOverflow {
                peptide: sequence_context(peptide),
            }
        })?);
    }

    let mut y_ions = Vec::with_capacity(capacity);
    let mut suffix_mass = 0_u64;
    for &residue in bytes.iter().rev().take(capacity) {
        suffix_mass = add_residue_mass(suffix_mass, residue, peptide)?;
        y_ions.push(
            suffix_mass
                .checked_add(WATER_MICRO_DA)
                .and_then(|mass| mass.checked_add(PROTON_MICRO_DA))
                .ok_or_else(|| YarpError::MassOverflow {
                    peptide: sequence_context(peptide),
                })?,
        );
    }

    Ok(FragmentIons {
        b_ions_micro_da: b_ions,
        y_ions_micro_da: y_ions,
    })
}

fn add_residue_mass(accumulator: u64, residue: u8, peptide: &str) -> Result<u64, YarpError> {
    let mass = residue_mass_micro_da(residue).ok_or_else(|| YarpError::Generation {
        peptide: sequence_context(peptide),
        message: format!("unsupported residue '{}'", char::from(residue)),
    })?;
    accumulator
        .checked_add(mass)
        .ok_or_else(|| YarpError::MassOverflow {
            peptide: sequence_context(peptide),
        })
}

/// Count occurrence-aware, same-series fragment matches within 0.01 Da.
///
/// The lower the returned value, the less similar the peptides' fragment-ion
/// series. Each ion occurrence can match at most one occurrence in the other
/// peptide.
///
/// # Errors
///
/// Returns an error when either peptide is invalid or mass accumulation
/// overflows.
pub fn shared_fragment_score(left: &str, right: &str) -> Result<usize, YarpError> {
    let left_ions = fragment_ions(left)?;
    let right_ions = fragment_ions(right)?;
    let b_matches = count_matches(&left_ions.b_ions_micro_da, &right_ions.b_ions_micro_da);
    let y_matches = count_matches(&left_ions.y_ions_micro_da, &right_ions.y_ions_micro_da);
    b_matches
        .checked_add(y_matches)
        .ok_or_else(|| YarpError::MassOverflow {
            peptide: sequence_context(left),
        })
}

fn count_matches(left: &[u64], right: &[u64]) -> usize {
    let mut left_index = 0;
    let mut right_index = 0;
    let mut matches = 0;
    while let (Some(&left_mass), Some(&right_mass)) = (left.get(left_index), right.get(right_index))
    {
        if left_mass.abs_diff(right_mass) <= MASS_TOLERANCE_MICRO_DA {
            matches += 1;
            left_index += 1;
            right_index += 1;
        } else if left_mass < right_mass {
            left_index += 1;
        } else {
            right_index += 1;
        }
    }
    matches
}

#[cfg(test)]
mod tests {
    use super::{
        add_residue_mass, fragment_ions, residue_mass_micro_da, shared_fragment_score, FragmentIons,
    };
    use crate::sequence::ACCEPTED_RESIDUES;

    #[test]
    fn every_accepted_residue_has_a_positive_mass() {
        for residue in ACCEPTED_RESIDUES.bytes() {
            assert!(residue_mass_micro_da(residue).is_some_and(|mass| mass > 0));
        }
        assert_eq!(residue_mass_micro_da(b'X'), None);
    }

    #[test]
    fn internal_mass_accumulation_rejects_unknowns_and_overflow() {
        assert!(add_residue_mass(0, b'X', "X").is_err());
        assert!(add_residue_mass(u64::MAX, b'A', "A").is_err());
        assert!(fragment_ions("").is_err());
        assert!(fragment_ions("X").is_err());
        assert!(shared_fragment_score("", "A").is_err());
        assert!(shared_fragment_score("A", "").is_err());
    }

    #[test]
    fn ga_fragment_masses_are_manually_derived() {
        let ions = fragment_ions("GA").expect("GA uses supported residues");
        assert_eq!(
            ions,
            FragmentIons {
                b_ions_micro_da: vec![58_028_740],
                y_ions_micro_da: vec![90_054_955],
            }
        );
    }

    #[test]
    fn isobaric_i_and_l_have_identical_fragment_masses() {
        assert_eq!(
            fragment_ions("AIK").expect("AIK is valid"),
            fragment_ions("ALK").expect("ALK is valid")
        );
    }

    #[test]
    fn u_and_o_use_the_reviewed_fixed_unit_masses() {
        let ions = fragment_ions("UO").expect("U and O are supported");
        assert_eq!(ions.b_ions_micro_da, [151_960_909]);
        assert_eq!(ions.y_ions_micro_da, [256_165_568]);
    }

    #[test]
    fn near_cross_series_masses_do_not_match() {
        assert_eq!(
            shared_fragment_score("AAM", "GYA").expect("oracle peptides are valid"),
            0
        );
    }

    #[test]
    fn score_is_symmetric_and_occurrence_aware() {
        let forward = shared_fragment_score("GAGA", "AGAG").expect("peptides are valid");
        let reverse = shared_fragment_score("AGAG", "GAGA").expect("peptides are valid");
        assert_eq!(forward, reverse);
        assert!(forward <= 6);
    }

    #[test]
    fn gak_lower_bound_is_not_hard_coded_to_two() {
        let score = shared_fragment_score("GAK", "AGK").expect("peptides are valid");
        assert!(
            score < 4,
            "the candidate must not look identical by construction"
        );
    }
}

use crate::error::YarpError;

/// Uppercase residues accepted by every YARP decoy method.
pub const ACCEPTED_RESIDUES: &str = "ACDEFGHIKLMNOPQRSTUVWY";

/// Return whether a residue belongs to the approved uppercase alphabet.
#[must_use]
pub fn is_supported_residue(residue: char) -> bool {
    residue.is_ascii_uppercase() && ACCEPTED_RESIDUES.contains(residue)
}

/// Validate a normalized (stop-marker-free) sequence.
pub(crate) fn validate_sequence(sequence: &str) -> Result<(), YarpError> {
    if sequence.is_empty() {
        return Err(YarpError::Generation {
            peptide: String::new(),
            message: "the sequence is empty".to_owned(),
        });
    }
    for (index, residue) in sequence.chars().enumerate() {
        if !is_supported_residue(residue) {
            return Err(YarpError::Generation {
                peptide: sequence_context(sequence),
                message: format!(
                    "unsupported residue '{residue}' at one-based position {}",
                    index + 1
                ),
            });
        }
    }
    Ok(())
}

pub(crate) fn sequence_context(sequence: &str) -> String {
    const DISPLAY_RESIDUES: usize = 32;
    let prefix: String = sequence.chars().take(DISPLAY_RESIDUES).collect();
    if prefix.len() == sequence.len() {
        prefix
    } else {
        format!("{prefix}… ({} bytes)", sequence.len())
    }
}

#[cfg(test)]
mod tests {
    use super::{is_supported_residue, ACCEPTED_RESIDUES};

    #[test]
    fn accepted_alphabet_is_explicit() {
        for residue in ACCEPTED_RESIDUES.chars() {
            assert!(is_supported_residue(residue));
        }
        for residue in ['B', 'J', 'X', 'Z', 'a', '*', '-'] {
            assert!(!is_supported_residue(residue));
        }
    }
}

use crate::config::Protease;

/// A zero-missed-cleavage peptide view with zero-based, half-open coordinates.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Peptide<'a> {
    /// Zero-based inclusive start residue.
    pub start: usize,
    /// Zero-based exclusive end residue.
    pub end: usize,
    /// Borrowed peptide sequence.
    pub sequence: &'a str,
}

/// Return whether the selected protease cleaves after `current` before `next`.
///
/// Trypsin cleaves after K or R unless the next residue is P. `None` denotes
/// the protein terminus, where terminal K/R is treated as a cleavage endpoint.
#[must_use]
pub fn cleaves_after(protease: Protease, current: u8, next: Option<u8>) -> bool {
    match protease {
        Protease::Trypsin => matches!(current, b'K' | b'R') && next != Some(b'P'),
    }
}

/// Digest a validated ASCII protein sequence with zero missed cleavages.
///
/// # Examples
///
/// ```
/// use yarp::{digest_sequence, Protease};
///
/// let peptides = digest_sequence("AKPAAR", Protease::Trypsin);
/// let sequences: Vec<_> = peptides.iter().map(|peptide| peptide.sequence).collect();
/// assert_eq!(sequences, ["AKPAAR"]);
/// ```
#[must_use]
pub fn digest_sequence(sequence: &str, protease: Protease) -> Vec<Peptide<'_>> {
    if sequence.is_empty() {
        return Vec::new();
    }

    let bytes = sequence.as_bytes();
    let mut peptides = Vec::new();
    let mut start = 0;
    for (index, &residue) in bytes.iter().enumerate() {
        if cleaves_after(protease, residue, bytes.get(index + 1).copied()) {
            let end = index + 1;
            peptides.push(Peptide {
                start,
                end,
                sequence: &sequence[start..end],
            });
            start = end;
        }
    }
    if start < bytes.len() {
        peptides.push(Peptide {
            start,
            end: bytes.len(),
            sequence: &sequence[start..],
        });
    }
    peptides
}

#[cfg(test)]
mod tests {
    use super::{cleaves_after, digest_sequence};
    use crate::config::Protease;
    use crate::sequence::ACCEPTED_RESIDUES;

    #[test]
    fn independently_enumerated_tryptic_example_has_expected_coordinates() {
        let actual = digest_sequence("MKRPAKQ", Protease::Trypsin);
        let observed: Vec<_> = actual
            .iter()
            .map(|peptide| (peptide.start, peptide.end, peptide.sequence))
            .collect();
        assert_eq!(observed, [(0, 2, "MK"), (2, 6, "RPAK"), (6, 7, "Q")]);
    }

    #[test]
    fn empty_sequence_has_no_peptides() {
        assert!(digest_sequence("", Protease::Trypsin).is_empty());
    }

    #[test]
    fn exhaustive_neighbor_table_matches_trypsin_rule() {
        for current in ACCEPTED_RESIDUES.bytes() {
            for next in ACCEPTED_RESIDUES.bytes() {
                let expected = matches!(current, b'K' | b'R') && next != b'P';
                assert_eq!(
                    cleaves_after(Protease::Trypsin, current, Some(next)),
                    expected,
                    "current={}, next={}",
                    char::from(current),
                    char::from(next)
                );
            }
        }
    }

    #[test]
    fn dense_cleavage_is_linear_and_complete() {
        let sequence = "KRKR";
        let observed: Vec<_> = digest_sequence(sequence, Protease::Trypsin)
            .iter()
            .map(|peptide| peptide.sequence)
            .collect();
        assert_eq!(observed, ["K", "R", "K", "R"]);
    }
}

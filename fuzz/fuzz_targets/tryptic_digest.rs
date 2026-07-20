#![no_main]

use libfuzzer_sys::fuzz_target;
use yarp::{cleaves_after, digest_sequence, Protease};

const ACCEPTED_RESIDUES: &[u8] = b"ACDEFGHIKLMNOPQRSTUVWY";
const MAX_INPUT_BYTES: usize = 4_096;

fn valid_sequence(data: &[u8]) -> String {
    let mut sequence = String::with_capacity(data.len());
    for byte in data {
        let residue = if ACCEPTED_RESIDUES.contains(byte) {
            *byte
        } else {
            ACCEPTED_RESIDUES[usize::from(*byte) % ACCEPTED_RESIDUES.len()]
        };
        sequence.push(char::from(residue));
    }
    sequence
}

fuzz_target!(|data: &[u8]| {
    if data.len() > MAX_INPUT_BYTES {
        return;
    }

    let sequence = valid_sequence(data);
    let first = digest_sequence(&sequence, Protease::Trypsin);
    let second = digest_sequence(&sequence, Protease::Trypsin);
    assert_eq!(first, second, "digestion must be deterministic");

    let mut next_start = 0;
    for peptide in &first {
        assert_eq!(peptide.start, next_start);
        assert!(peptide.start < peptide.end);
        assert!(peptide.end <= sequence.len());
        assert_eq!(
            sequence.get(peptide.start..peptide.end),
            Some(peptide.sequence)
        );

        let bytes = peptide.sequence.as_bytes();
        for index in 0..bytes.len().saturating_sub(1) {
            assert!(!cleaves_after(
                Protease::Trypsin,
                bytes[index],
                bytes.get(index + 1).copied()
            ));
        }

        if peptide.end < sequence.len()
            || peptide
                .sequence
                .as_bytes()
                .last()
                .is_some_and(|residue| matches!(residue, b'K' | b'R'))
        {
            let terminal = peptide.sequence.as_bytes().last().copied();
            assert!(terminal.is_some());
            if let Some(terminal) = terminal {
                assert!(cleaves_after(
                    Protease::Trypsin,
                    terminal,
                    sequence.as_bytes().get(peptide.end).copied()
                ));
            }
        }
        next_start = peptide.end;
    }

    assert_eq!(next_start, sequence.len());
    let reconstructed: String = first.iter().map(|peptide| peptide.sequence).collect();
    assert_eq!(reconstructed, sequence);
});

#![no_main]

use libfuzzer_sys::fuzz_target;
use yarp::{digest_sequence, generate_decoy, DecoyMethod, GenerationConfig, Protease};

const ACCEPTED_RESIDUES: &[u8] = b"ACDEFGHIKLMNOPQRSTUVWY";
const CONTROL_BYTES: usize = 10;
const MAX_INPUT_BYTES: usize = 4_096;
const MAX_SHUFFLES: usize = 20;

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

fn residue_counts(sequence: &str) -> [usize; 256] {
    let mut counts = [0; 256];
    for residue in sequence.bytes() {
        counts[usize::from(residue)] += 1;
    }
    counts
}

fuzz_target!(|data: &[u8]| {
    if data.len() > MAX_INPUT_BYTES {
        return;
    }

    let mut seed_bytes = [0; 8];
    for (destination, source) in seed_bytes.iter_mut().zip(data.iter().take(8)) {
        *destination = *source;
    }
    let seed = u64::from_le_bytes(seed_bytes);
    let decoy_method = if data.get(8).is_some_and(|byte| byte & 1 == 0) {
        DecoyMethod::Reverse
    } else {
        DecoyMethod::Shuffle
    };
    let num_shuffles = data
        .get(9)
        .map_or(1, |byte| usize::from(*byte) % MAX_SHUFFLES + 1);
    let sequence_data = data.get(CONTROL_BYTES..).unwrap_or(data);
    let sequence = valid_sequence(sequence_data);
    let config = GenerationConfig {
        decoy_method,
        decoy_prefix: "DECOY_".to_owned(),
        seed,
        protease: Protease::Trypsin,
        num_shuffles,
    };

    let first = generate_decoy(&sequence, &config);
    let second = generate_decoy(&sequence, &config);
    assert_eq!(
        first.as_ref().map_err(ToString::to_string),
        second.as_ref().map_err(ToString::to_string),
        "generation must be deterministic"
    );

    if let Ok(decoy) = first {
        assert_eq!(decoy.sequence.len(), sequence.len());
        assert_eq!(residue_counts(&decoy.sequence), residue_counts(&sequence));

        let target_peptides = digest_sequence(&sequence, Protease::Trypsin);
        let decoy_peptides = digest_sequence(&decoy.sequence, Protease::Trypsin);
        assert_eq!(target_peptides.len(), decoy_peptides.len());
        for (target, generated) in target_peptides.iter().zip(&decoy_peptides) {
            assert_eq!(target.sequence.len(), generated.sequence.len());
            assert_eq!(
                residue_counts(target.sequence),
                residue_counts(generated.sequence)
            );
        }
    }
});

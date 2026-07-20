#![no_main]

use libfuzzer_sys::fuzz_target;
use yarp::{fragment_ions, shared_fragment_score};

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

    let (left_data, right_data) = if let Some(split) = data.iter().position(|byte| *byte == b'|') {
        (&data[..split], &data[split.saturating_add(1)..])
    } else {
        let split = data
            .first()
            .map_or(0, |byte| usize::from(*byte) % data.len().saturating_add(1));
        (&data[..split], &data[split..])
    };
    let left = valid_sequence(left_data);
    let right = valid_sequence(right_data);

    let left_ions = fragment_ions(&left);
    assert_eq!(
        left_ions.as_ref().map_err(ToString::to_string),
        fragment_ions(&left).as_ref().map_err(ToString::to_string),
        "fragment calculation must be deterministic"
    );
    if let Ok(ions) = left_ions {
        let expected_count = left.len().saturating_sub(1);
        assert_eq!(ions.b_ions_micro_da.len(), expected_count);
        assert_eq!(ions.y_ions_micro_da.len(), expected_count);
        assert!(ions
            .b_ions_micro_da
            .windows(2)
            .all(|pair| pair[0] < pair[1]));
        assert!(ions
            .y_ions_micro_da
            .windows(2)
            .all(|pair| pair[0] < pair[1]));
    }

    if !left.is_empty() && !right.is_empty() {
        let forward = shared_fragment_score(&left, &right);
        let reverse = shared_fragment_score(&right, &left);
        assert_eq!(
            forward.as_ref().map_err(ToString::to_string),
            reverse.as_ref().map_err(ToString::to_string),
            "fragment scoring must be symmetric"
        );
        if let Ok(score) = forward {
            let maximum = left
                .len()
                .min(right.len())
                .saturating_sub(1)
                .saturating_mul(2);
            assert!(score <= maximum);
        }

        let self_score = shared_fragment_score(&left, &left);
        assert_eq!(
            self_score.map_err(|error| error.to_string()),
            Ok(left.len().saturating_sub(1).saturating_mul(2))
        );
    }
});

#![no_main]

use std::io::Cursor;

use libfuzzer_sys::fuzz_target;
use yarp::{process_fasta, DecoyMethod, GenerationConfig, ProcessReport, Protease};

const MAX_INPUT_BYTES: usize = 4_096;

#[derive(Debug, Eq, PartialEq)]
enum Outcome {
    Success(ProcessReport),
    Rejected(String),
}

fn config(decoy_prefix: String) -> GenerationConfig {
    GenerationConfig {
        decoy_method: DecoyMethod::Reverse,
        decoy_prefix,
        seed: 1_337,
        protease: Protease::Trypsin,
        num_shuffles: 1,
    }
}

fn run(input: &[u8], decoy_prefix: String) -> (Outcome, Vec<u8>) {
    let mut reader = Cursor::new(input);
    let mut output = Vec::new();
    let outcome = match process_fasta(&config(decoy_prefix), &mut reader, &mut output) {
        Ok(report) => Outcome::Success(report),
        Err(error) => Outcome::Rejected(error.to_string()),
    };
    (outcome, output)
}

fn unused_header_prefix(fasta: &[u8]) -> Option<String> {
    for suffix in 0..=fasta.len() {
        let candidate = format!("YARP_FUZZ_REPARSE_{suffix}_");
        let conflicts = fasta.split(|byte| *byte == b'\n').any(|line| {
            line.strip_prefix(b">")
                .is_some_and(|header| header.starts_with(candidate.as_bytes()))
        });
        if !conflicts {
            return Some(candidate);
        }
    }
    None
}

fuzz_target!(|data: &[u8]| {
    if data.len() > MAX_INPUT_BYTES {
        return;
    }

    let first = run(data, "DECOY_".to_owned());
    let second = run(data, "DECOY_".to_owned());
    assert_eq!(first, second, "the parser result must be deterministic");

    if matches!(&first.0, Outcome::Success(_)) {
        let prefix = unused_header_prefix(&first.1);
        assert!(
            prefix.is_some(),
            "a bounded collision-free prefix must exist"
        );
        if let Some(prefix) = prefix {
            let reparsed = run(&first.1, prefix);
            assert!(
                matches!(&reparsed.0, Outcome::Success(_)),
                "successful FASTA output must be accepted as FASTA input: {:?}",
                reparsed.0
            );
        }
    }
});

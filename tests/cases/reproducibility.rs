use std::collections::BTreeMap;
use std::ffi::OsString;
use std::io::Cursor;

use yarp::{generate_decoy, process_fasta, DecoyMethod};

use crate::common::{
    config, parse_normalized_fasta, run_cli, stderr_text, stdout_text, temporary_fasta,
};

#[test]
fn exact_seeded_cli_golden_includes_algorithm_and_scoring_versions() {
    let (directory, input) = temporary_fasta(b">reviewed\nPEPTIDER\n");
    let result = run_cli(
        directory.path(),
        [
            OsString::from("--fasta-file"),
            input.as_os_str().to_owned(),
            OsString::from("--decoy-method"),
            OsString::from("shuffle"),
            OsString::from("--seed"),
            OsString::from("1337"),
            OsString::from("--num-shuffles"),
            OsString::from("20"),
        ],
    );
    assert!(result.status.success(), "{}", stderr_text(&result));
    assert_eq!(
        stdout_text(&result),
        ">reviewed\nPEPTIDER\n>DECOY_reviewed\nEEITDPPR\n"
    );
    assert_eq!(
        stderr_text(&result),
        concat!(
            "yarp v",
            env!("CARGO_PKG_VERSION"),
            "; algorithm=shuffle-v1; scoring=fragment-v1; method=Shuffle; ",
            "protease=Trypsin; seed=1337; shuffles=20\n",
            "Processed 1 FASTA entries; output records: 2; normalized terminal stops: 0; ",
            "unchanged decoy proteins: 0; unavoidable peptide identities: 0\n"
        )
    );
}

#[test]
fn peptide_mapping_is_independent_of_record_order_unrelated_records_and_duplicates() {
    let baseline = shuffle_mappings(b">a\nPEPTIDER\n>b\nACDE\n>c\nRPAK\n");
    let reordered = shuffle_mappings(b">c\nRPAK\n>a\nPEPTIDER\n>b\nACDE\n");
    let inserted_and_duplicated =
        shuffle_mappings(b">unrelated\nGAK\n>b\nACDE\n>a-copy\nPEPTIDER\n>c\nRPAK\n>a\nPEPTIDER\n");
    assert_eq!(baseline, reordered);
    for (target, decoy) in &baseline {
        assert_eq!(inserted_and_duplicated.get(target), Some(decoy));
    }
}

#[test]
fn repeated_runs_and_line_endings_have_byte_identical_seeded_output() {
    let generation = shuffle_config();
    let lf = process(&generation, b">one\nPEPTIDER\n>two\nACDE\n");
    let repeated = process(&generation, b">one\nPEPTIDER\n>two\nACDE\n");
    let crlf = process(&generation, b">one\r\nPEPTIDER\r\n>two\r\nACDE\r\n");
    assert_eq!(lf, repeated);
    assert_eq!(lf, crlf);
}

#[test]
fn full_u64_seed_domain_is_accepted_and_changes_the_mapping() {
    let peptide = "ACDEFGHILMNPQSTVWYK";
    let mut zero = shuffle_config();
    zero.seed = 0;
    zero.num_shuffles = 1;
    let mut maximum = shuffle_config();
    maximum.seed = u64::MAX;
    maximum.num_shuffles = 1;
    let zero_result = generate_decoy(peptide, &zero).expect("seed zero should be accepted");
    let maximum_result =
        generate_decoy(peptide, &maximum).expect("the maximum u64 seed should be accepted");
    assert_eq!(zero_result.sequence, "GLEQWTNHDYFVMACPSIK");
    assert_eq!(maximum_result.sequence, "FQINHCYLPEDGWMAVTSK");
    assert_ne!(zero_result.sequence, maximum_result.sequence);
}

fn shuffle_config() -> yarp::GenerationConfig {
    let mut generation = config(DecoyMethod::Shuffle);
    generation.num_shuffles = 20;
    generation
}

fn process(generation: &yarp::GenerationConfig, input: &[u8]) -> Vec<u8> {
    let mut reader = Cursor::new(input);
    let mut output = Vec::new();
    process_fasta(generation, &mut reader, &mut output)
        .expect("the reproducibility FASTA should process successfully");
    output
}

fn shuffle_mappings(input: &[u8]) -> BTreeMap<String, String> {
    let output = process(&shuffle_config(), input);
    let text = std::str::from_utf8(&output).expect("generated FASTA should be UTF-8");
    let records = parse_normalized_fasta(text).expect("generated FASTA should reparse");
    let mut mappings = BTreeMap::new();
    for pair in records.chunks_exact(2) {
        mappings.insert(pair[0].1.clone(), pair[1].1.clone());
    }
    mappings
}

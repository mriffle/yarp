use std::ffi::OsString;
use std::fs;
use std::io::Cursor;

use tempfile::tempdir;
use yarp::{
    digest_sequence, fragment_ions, generate_decoy, process_fasta, shared_fragment_score,
    DecoyMethod, Protease, YarpError,
};

use crate::common::{
    config, reference_tryptic_segments, run_cli, stderr_text, stdout_text, FailingWriter,
};

#[test]
fn reg_proline_001_akaapk_boundary_is_not_suppressed() {
    for method in [DecoyMethod::Reverse, DecoyMethod::Shuffle] {
        let result = generate_decoy("AKAAPK", &config(method))
            .expect("AKAAPK has valid constrained rearrangements");
        let segments: Vec<_> = digest_sequence(&result.sequence, Protease::Trypsin)
            .iter()
            .map(|peptide| peptide.sequence.len())
            .collect();
        assert_eq!(segments, [2, 4]);
    }
}

#[test]
fn reg_proline_002_internal_kp_and_rp_do_not_create_cleavage() {
    for target in ["AKPAAK", "ARPAAR"] {
        for method in [DecoyMethod::Reverse, DecoyMethod::Shuffle] {
            let result = generate_decoy(target, &config(method))
                .expect("protected KP/RP input should generate");
            assert_eq!(
                reference_tryptic_segments(&result.sequence).len(),
                reference_tryptic_segments(target).len()
            );
            assert!(
                result
                    .sequence
                    .as_bytes()
                    .windows(2)
                    .any(|pair| { matches!(pair, [b'K' | b'R', b'P']) }),
                "protected pair disappeared for {target} under {method:?}"
            );
        }
    }
}

#[test]
fn reg_proline_003_rearranged_following_segment_preserves_preceding_cleavage() {
    let target = "AKAPAK";
    for method in [DecoyMethod::Reverse, DecoyMethod::Shuffle] {
        let result = generate_decoy(target, &config(method))
            .expect("the following segment has valid non-proline-leading orderings");
        let lengths: Vec<_> = reference_tryptic_segments(&result.sequence)
            .iter()
            .map(|peptide| peptide.len())
            .collect();
        assert_eq!(lengths, [2, 4]);
        assert_ne!(result.sequence.as_bytes().get(2), Some(&b'P'));
    }
}

#[test]
fn reg_shuffle_000_zero_attempts_are_rejected() {
    let mut generation = config(DecoyMethod::Shuffle);
    generation.num_shuffles = 0;
    let error = generate_decoy("PEPTIDER", &generation)
        .expect_err("zero candidate attempts must be rejected");
    assert!(matches!(error, YarpError::Configuration { .. }));
}

#[test]
fn reg_collision_001_two_residue_identity_is_reported() {
    let directory = tempdir().expect("a temporary test directory should be available");
    let input = directory.path().join("two-residue.fasta");
    fs::write(&input, b">short\nAK\n").expect("the collision fixture should be writable");
    let output = run_cli(
        directory.path(),
        [
            OsString::from("--fasta-file"),
            input.into_os_string(),
            OsString::from("--decoy-method"),
            OsString::from("shuffle"),
            OsString::from("--num-shuffles"),
            OsString::from("20"),
        ],
    );
    assert!(output.status.success());
    assert!(stderr_text(&output).contains("unchanged decoy proteins: 1"));
    assert!(stderr_text(&output).contains("unavoidable peptide identities: 1"));
}

#[test]
fn reg_collision_002_homopolymer_identity_is_counted() {
    let result = generate_decoy("AAAA", &config(DecoyMethod::Shuffle))
        .expect("the unavoidable homopolymer identity should be reported");
    assert_eq!(result.sequence, "AAAA");
    assert_eq!(result.unavoidable_peptide_identities, 1);
}

#[test]
fn reg_collision_003_target_candidate_retries_then_succeeds() {
    let mut one_attempt = config(DecoyMethod::Shuffle);
    one_attempt.num_shuffles = 1;
    assert!(generate_decoy("GAK", &one_attempt).is_err());
    one_attempt.num_shuffles = 2;
    let result = generate_decoy("GAK", &one_attempt)
        .expect("the second candidate in the stream is distinct");
    assert_eq!(result.sequence, "AGK");
}

#[test]
fn reg_mass_001_unsupported_residues_never_have_zero_mass_fallback() {
    for peptide in ["AB", "AJ", "AX", "AZ", "Aa"] {
        assert!(
            fragment_ions(peptide).is_err(),
            "{peptide} should be rejected"
        );
    }
}

#[test]
fn reg_mass_002_gak_score_uses_exact_integer_masses() {
    assert_eq!(
        shared_fragment_score("GAK", "AGK").expect("both peptides are valid"),
        2
    );
}

#[test]
fn reg_mass_003_cross_series_nominal_match_is_not_counted() {
    assert_eq!(
        shared_fragment_score("AAM", "GYA").expect("both peptides are valid"),
        0
    );
}

#[test]
fn reg_fasta_001_sequence_before_header_is_a_clean_error() {
    let mut reader = Cursor::new(b"ACDE\n".as_slice());
    let mut output = Vec::new();
    let error = process_fasta(&config(DecoyMethod::Reverse), &mut reader, &mut output)
        .expect_err("sequence-only input should fail");
    assert!(matches!(error, YarpError::MalformedFasta { line: 1, .. }));
    assert!(output.is_empty());
}

#[test]
fn reg_fasta_002_empty_record_is_explicit() {
    let mut reader = Cursor::new(b">empty\n".as_slice());
    let mut output = Vec::new();
    let error = process_fasta(&config(DecoyMethod::Reverse), &mut reader, &mut output)
        .expect_err("an empty record should fail");
    assert!(error.to_string().contains("sequence is empty"));
    assert!(output.is_empty());
}

#[test]
fn reg_fasta_003_invalid_utf8_is_typed_without_output() {
    let mut reader = Cursor::new(b">bad\nA\xff\n".as_slice());
    let mut output = Vec::new();
    let error = process_fasta(&config(DecoyMethod::Reverse), &mut reader, &mut output)
        .expect_err("invalid UTF-8 should fail");
    assert!(matches!(error, YarpError::InvalidUtf8 { line: 2, .. }));
    assert!(output.is_empty());
}

#[test]
fn reg_io_001_read_only_input_directory_needs_no_adjacent_write() {
    let directory = tempdir().expect("a temporary test directory should be available");
    let input_directory = directory.path().join("read-only");
    fs::create_dir(&input_directory).expect("the input directory should be creatable");
    let input = input_directory.join("input.fasta");
    fs::write(&input, b">one\nACDK\n").expect("the input should be writable initially");
    let original_permissions = fs::metadata(&input_directory)
        .expect("directory metadata should be readable")
        .permissions();
    set_directory_read_only(&input_directory);
    let output = run_cli(
        directory.path(),
        [OsString::from("--fasta-file"), input.as_os_str().to_owned()],
    );
    fs::set_permissions(&input_directory, original_permissions)
        .expect("temporary directory permissions should be restorable");
    assert!(output.status.success(), "{}", stderr_text(&output));
    assert!(stdout_text(&output).starts_with(">one\n"));
}

#[test]
fn reg_io_002_midway_writer_failure_has_deterministic_partial_output() {
    let mut reader = Cursor::new(b">one\nACDK\n".as_slice());
    let mut writer = FailingWriter::after(11);
    let error = process_fasta(&config(DecoyMethod::Reverse), &mut reader, &mut writer)
        .expect_err("the injected partial writer should fail");
    assert!(matches!(error, YarpError::OutputWrite { .. }));
    assert_eq!(writer.bytes, b">one\nACDK\n>");
}

#[test]
fn reg_repro_001_and_002_record_order_and_duplicate_do_not_change_mapping() {
    let target = "PEPTIDER";
    let baseline = generate_decoy(target, &config(DecoyMethod::Shuffle))
        .expect("the baseline peptide should shuffle");
    for _occurrence in 0..3 {
        assert_eq!(
            generate_decoy(target, &config(DecoyMethod::Shuffle))
                .expect("repeated occurrences should shuffle"),
            baseline
        );
        generate_decoy("ACDE", &config(DecoyMethod::Shuffle))
            .expect("an unrelated peptide should not affect later mappings");
    }
    assert_eq!(
        generate_decoy(target, &config(DecoyMethod::Shuffle))
            .expect("mapping after unrelated work should remain stable"),
        baseline
    );
}

#[cfg(unix)]
fn set_directory_read_only(path: &std::path::Path) {
    use std::os::unix::fs::PermissionsExt;

    fs::set_permissions(path, fs::Permissions::from_mode(0o555))
        .expect("the input directory should be made read-only");
}

#[cfg(not(unix))]
fn set_directory_read_only(_path: &std::path::Path) {}

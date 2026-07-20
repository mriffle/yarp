use std::ffi::OsString;
use std::io::Cursor;

use yarp::{process_fasta, DecoyMethod, ProcessReport};

use crate::common::{
    config, parse_normalized_fasta, run_cli, stderr_text, stdout_text, temporary_fasta,
};

#[test]
fn multiline_crlf_blank_lines_and_terminal_stop_have_exact_normalized_output() {
    let input = b">one description\r\nAC\r\nDK*\r\n\r\n>two\r\nGGA";
    let mut reader = Cursor::new(input.as_slice());
    let mut output = Vec::new();
    let report = process_fasta(&config(DecoyMethod::Reverse), &mut reader, &mut output)
        .expect("the independently specified FASTA should be valid");
    assert_eq!(
        std::str::from_utf8(&output).expect("serialized FASTA should be UTF-8"),
        ">one description\nACDK\n>DECOY_one description\nDCAK\n>two\nGGA\n>DECOY_two\nAGG\n"
    );
    assert_eq!(
        report,
        ProcessReport {
            target_records: 2,
            output_records: 4,
            normalized_terminal_stops: 1,
            unchanged_decoy_proteins: 0,
            unavoidable_peptide_identities: 0,
        }
    );
}

#[test]
fn cli_stdout_and_stable_diagnostics_are_exact_and_separated() {
    let (directory, input) = temporary_fasta(b">one\nACDK\n");
    let result = run_cli(
        directory.path(),
        [OsString::from("--fasta-file"), input.as_os_str().to_owned()],
    );
    assert!(result.status.success());
    assert_eq!(stdout_text(&result), ">one\nACDK\n>DECOY_one\nDCAK\n");
    assert_eq!(
        stderr_text(&result),
        concat!(
            "yarp v",
            env!("CARGO_PKG_VERSION"),
            "; algorithm=shuffle-v1; scoring=fragment-v1; method=Reverse; ",
            "protease=Trypsin; seed=1337; shuffles=1\n",
            "Processed 1 FASTA entries; output records: 2; normalized terminal stops: 0; ",
            "unchanged decoy proteins: 0; unavoidable peptide identities: 0\n"
        )
    );
    assert!(!stdout_text(&result).contains("Processed"));
    assert!(!stdout_text(&result).contains("yarp v"));
}

#[test]
fn output_reparses_with_adjacent_target_decoy_pairs_and_twice_the_record_count() {
    let (directory, input) = temporary_fasta(
        b">sp|P00001|ONE description\nACD\nEK\n>second header\nGAUO*\n>third\nMKRK\n",
    );
    let result = run_cli(
        directory.path(),
        [OsString::from("--fasta-file"), input.as_os_str().to_owned()],
    );
    assert!(result.status.success(), "{}", stderr_text(&result));
    let records = parse_normalized_fasta(stdout_text(&result))
        .expect("YARP output should independently reparse as normalized FASTA");
    assert_eq!(records.len(), 6);
    assert_eq!(records[0].0, "sp|P00001|ONE description");
    assert_eq!(records[0].1, "ACDEK");
    assert_eq!(records[1].0, "DECOY_sp|P00001|ONE description");
    assert_eq!(records[2].0, "second header");
    assert_eq!(records[2].1, "GAUO");
    assert_eq!(records[3].0, "DECOY_second header");
    assert_eq!(records[4].0, "third");
    assert_eq!(records[5].0, "DECOY_third");
    for pair in records.chunks_exact(2) {
        assert_eq!(pair[0].1.len(), pair[1].1.len());
        assert_eq!(pair[1].0, format!("DECOY_{}", pair[0].0));
    }
}

#[test]
fn custom_prefix_and_unicode_header_are_preserved_exactly() {
    let (directory, input) = temporary_fasta(">sp|P1|PROT description µ\nACDE\n".as_bytes());
    let result = run_cli(
        directory.path(),
        [
            OsString::from("--fasta-file"),
            input.as_os_str().to_owned(),
            OsString::from("--decoy-prefix"),
            OsString::from("REV_"),
        ],
    );
    assert!(result.status.success());
    assert_eq!(
        stdout_text(&result),
        ">sp|P1|PROT description µ\nACDE\n>REV_sp|P1|PROT description µ\nEDCA\n"
    );
}

#[test]
fn supported_selenocysteine_and_pyrrolysine_are_accepted() {
    let mut reader = Cursor::new(b">uo\nUO\n".as_slice());
    let mut output = Vec::new();
    process_fasta(&config(DecoyMethod::Reverse), &mut reader, &mut output)
        .expect("U and O are explicitly accepted residues");
    assert_eq!(output, b">uo\nUO\n>DECOY_uo\nOU\n");
}

#[test]
fn long_header_and_line_cross_buffer_boundaries_without_truncation() {
    let header = "h".repeat(8_193);
    let sequence = "A".repeat(16_385);
    let input = format!(">{header}\n{sequence}\n");
    let mut reader = Cursor::new(input.as_bytes());
    let mut output = Vec::new();
    let report = process_fasta(&config(DecoyMethod::Reverse), &mut reader, &mut output)
        .expect("there is no arbitrary biological line-length limit");
    assert_eq!(report.target_records, 1);
    let records = parse_normalized_fasta(
        std::str::from_utf8(&output).expect("serialized long FASTA should be UTF-8"),
    )
    .expect("long output should remain valid normalized FASTA");
    assert_eq!(records[0], (header.clone(), sequence.clone()));
    assert_eq!(records[1], (format!("DECOY_{header}"), sequence));
}

#[test]
fn malformed_fasta_matrix_returns_contextual_errors_without_panicking() {
    let cases: &[(&str, &[u8], &str)] = &[
        ("empty file", b"", "contains no records"),
        (
            "sequence before header",
            b"ACDE\n",
            "before the first header",
        ),
        ("bare header", b">\n", "header is empty"),
        ("empty record", b">one\n>two\nACDE\n", "sequence is empty"),
        (
            "leading header whitespace",
            b" >one\nACDE\n",
            "before the first header",
        ),
        (
            "sequence whitespace",
            b">one\nAC DE\n",
            "invalid residue ' '",
        ),
        ("internal stop", b">one\nAC*D\n", "terminal stop marker"),
        ("repeated stop", b">one\nAC**\n", "terminal stop marker"),
        ("lowercase", b">one\nACdE\n", "invalid residue 'd'"),
        ("ambiguity B", b">one\nAB\n", "invalid residue 'B'"),
        ("ambiguity J", b">one\nAJ\n", "invalid residue 'J'"),
        ("ambiguity X", b">one\nAX\n", "invalid residue 'X'"),
        ("ambiguity Z", b">one\nAZ\n", "invalid residue 'Z'"),
        ("digit", b">one\nA1\n", "invalid residue '1'"),
        ("punctuation", b">one\nA-\n", "invalid residue '-'"),
        (
            "comment",
            b">one\n;not accepted\n",
            "comment lines are not accepted",
        ),
        (
            "duplicate header",
            b">one\nAC\n>one\nDE\n",
            "duplicate header",
        ),
        (
            "already prefixed",
            b">DECOY_one\nACDE\n",
            "already has the configured decoy prefix",
        ),
        ("stop-only", b">one\n*\n", "empty after normalization"),
    ];
    for (name, input, expected_message) in cases {
        let mut reader = Cursor::new(*input);
        let mut output = Vec::new();
        let error = process_fasta(&config(DecoyMethod::Reverse), &mut reader, &mut output)
            .expect_err("the malformed FASTA case should fail");
        let message = error.to_string();
        assert!(
            message.contains(expected_message),
            "{name} produced unexpected error: {message}"
        );
        assert!(!message.contains("panicked"));
    }
}

#[test]
fn invalid_cli_input_has_nonzero_exit_contextual_stderr_and_no_fasta_stdout() {
    let (directory, input) = temporary_fasta(b">bad record\nACXE\n");
    let result = run_cli(
        directory.path(),
        [OsString::from("--fasta-file"), input.as_os_str().to_owned()],
    );
    assert_eq!(result.status.code(), Some(1));
    assert!(stdout_text(&result).is_empty());
    assert!(stderr_text(&result).contains("invalid residue 'X'"));
    assert!(stderr_text(&result).contains("line 2"));
    assert!(stderr_text(&result).contains("record 'bad record'"));
    assert!(stderr_text(&result).contains("position 3"));
    assert!(!stderr_text(&result).contains("panicked"));
}

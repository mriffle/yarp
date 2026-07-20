use std::io::{BufReader, Cursor};

use yarp::{process_fasta, write_report, DecoyMethod, ProcessReport, YarpError};

use crate::common::{config, FailingReader, FailingWriter};

#[test]
fn reader_failure_before_first_record_is_typed_and_has_no_output() {
    let failing = FailingReader::new(b">one\nACDE\n", 0);
    let mut reader = BufReader::new(failing);
    let mut output = Vec::new();
    let error = process_fasta(&config(DecoyMethod::Reverse), &mut reader, &mut output)
        .expect_err("the injected reader failure should be returned");
    assert!(matches!(error, YarpError::InputRead { line: 1, .. }));
    assert!(output.is_empty());
}

#[test]
fn reader_failure_mid_record_is_typed_and_emits_no_incomplete_record() {
    let failing = FailingReader::new(b">one\nACDE\n", 8);
    let mut reader = BufReader::with_capacity(3, failing);
    let mut output = Vec::new();
    let error = process_fasta(&config(DecoyMethod::Reverse), &mut reader, &mut output)
        .expect_err("the mid-record reader failure should be returned");
    assert!(matches!(error, YarpError::InputRead { .. }));
    assert!(error.to_string().contains("injected reader failure"));
    assert!(output.is_empty());
}

#[test]
fn later_input_error_leaves_only_the_complete_earlier_pair() {
    let input = b">good\nACDK\n>bad\nAX\n";
    let mut reader = Cursor::new(input.as_slice());
    let mut output = Vec::new();
    let error = process_fasta(&config(DecoyMethod::Reverse), &mut reader, &mut output)
        .expect_err("the second record has an unsupported residue");
    assert!(matches!(error, YarpError::InvalidResidue { .. }));
    assert_eq!(output, b">good\nACDK\n>DECOY_good\nDCAK\n");
}

#[test]
fn writer_failure_before_and_mid_pair_is_contextual_and_partial_bytes_are_exact() {
    for failure_offset in [0, 5, 17] {
        let mut reader = Cursor::new(b">one\nACDK\n".as_slice());
        let mut writer = FailingWriter::after(failure_offset);
        let error = process_fasta(&config(DecoyMethod::Reverse), &mut reader, &mut writer)
            .expect_err("the injected broken pipe should be returned");
        assert!(matches!(
            error,
            YarpError::OutputWrite {
                stage: "target/decoy record pair",
                ..
            }
        ));
        assert_eq!(writer.bytes.len(), failure_offset);
        assert_eq!(
            writer.bytes,
            b">one\nACDK\n>DECOY_one\nDCAK\n"[..failure_offset]
        );
    }
}

#[test]
fn output_flush_failure_is_returned_after_serialized_pair() {
    let mut reader = Cursor::new(b">one\nACDK\n".as_slice());
    let mut writer = FailingWriter::on_flush();
    let error = process_fasta(&config(DecoyMethod::Reverse), &mut reader, &mut writer)
        .expect_err("the injected output flush failure should be returned");
    assert!(matches!(
        error,
        YarpError::OutputWrite {
            stage: "FASTA output flush",
            ..
        }
    ));
    assert_eq!(writer.bytes, b">one\nACDK\n>DECOY_one\nDCAK\n");
}

#[test]
fn diagnostic_writer_failure_is_typed() {
    let mut writer = FailingWriter::after(0);
    let error = write_report(
        &mut writer,
        ProcessReport {
            target_records: 1,
            output_records: 2,
            ..ProcessReport::default()
        },
    )
    .expect_err("the injected diagnostic failure should be returned");
    assert!(matches!(error, YarpError::DiagnosticWrite { .. }));
}

#[test]
fn invalid_utf8_is_typed_and_does_not_emit_the_record() {
    let mut reader = Cursor::new(b">one\nAC\xffE\n".as_slice());
    let mut output = Vec::new();
    let error = process_fasta(&config(DecoyMethod::Reverse), &mut reader, &mut output)
        .expect_err("invalid UTF-8 must be rejected");
    assert!(matches!(error, YarpError::InvalidUtf8 { line: 2, .. }));
    assert!(output.is_empty());
}

use std::collections::HashSet;
use std::io::{BufRead, Write};

use crate::config::GenerationConfig;
use crate::decoy_generation::generate_decoy;
use crate::error::YarpError;
use crate::sequence::is_supported_residue;

/// Summary of a completed target-decoy streaming run.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct ProcessReport {
    /// Number of accepted target records.
    pub target_records: usize,
    /// Number of serialized target plus decoy records.
    pub output_records: usize,
    /// Number of accepted single terminal stop markers removed from targets.
    pub normalized_terminal_stops: usize,
    /// Number of target records whose protein decoy was identical.
    pub unchanged_decoy_proteins: usize,
    /// Number of constrained peptides for which identity was unavoidable.
    pub unavoidable_peptide_identities: usize,
}

#[derive(Debug)]
struct PendingRecord {
    header: String,
    header_line: usize,
    sequence: String,
    terminal_stop_seen: bool,
    last_sequence_line: usize,
}

/// Stream a strict FASTA input into adjacent target/decoy output pairs.
///
/// Records are emitted one at a time, so a write failure can leave complete
/// earlier record pairs and a partial current pair in a stream. Callers that
/// need atomic file output must write to a temporary file and rename it after
/// successful completion.
///
/// # Examples
///
/// ```
/// use std::io::Cursor;
/// use yarp::{process_fasta, DecoyMethod, GenerationConfig, Protease};
///
/// # fn main() -> Result<(), yarp::YarpError> {
/// let config = GenerationConfig {
///     decoy_method: DecoyMethod::Reverse,
///     decoy_prefix: "DECOY_".to_owned(),
///     seed: 1337,
///     protease: Protease::Trypsin,
///     num_shuffles: 1,
/// };
/// let mut input = Cursor::new(b">protein\nPEPTIDEK\n");
/// let mut output = Vec::new();
/// let report = process_fasta(&config, &mut input, &mut output)?;
/// assert_eq!(report.output_records, 2);
/// assert!(output.starts_with(b">protein\n"));
/// # Ok(())
/// # }
/// ```
///
/// # Errors
///
/// Returns a contextual typed error for malformed FASTA, invalid residues,
/// generation failures, reader failures, or writer failures.
pub fn process_fasta<R: BufRead, W: Write>(
    config: &GenerationConfig,
    reader: &mut R,
    writer: &mut W,
) -> Result<ProcessReport, YarpError> {
    config.validate()?;
    let mut line_number = 0_usize;
    let mut raw_line = Vec::new();
    let mut current: Option<PendingRecord> = None;
    let mut headers = HashSet::new();
    let mut report = ProcessReport::default();

    loop {
        raw_line.clear();
        let bytes_read =
            reader
                .read_until(b'\n', &mut raw_line)
                .map_err(|source| YarpError::InputRead {
                    line: line_number.saturating_add(1),
                    source,
                })?;
        if bytes_read == 0 {
            break;
        }
        line_number = line_number
            .checked_add(1)
            .ok_or_else(|| YarpError::MalformedFasta {
                line: usize::MAX,
                record: current.as_ref().map(|record| record.header.clone()),
                message: "line counter overflow".to_owned(),
            })?;
        strip_line_ending(&mut raw_line);
        let line = std::str::from_utf8(&raw_line).map_err(|source| YarpError::InvalidUtf8 {
            line: line_number,
            source,
        })?;

        if line.is_empty() {
            continue;
        }
        if let Some(header) = line.strip_prefix('>') {
            if let Some(record) = current.take() {
                emit_record(config, record, writer, &mut report)?;
            }
            validate_header(header, line_number, config, &mut headers)?;
            current = Some(PendingRecord {
                header: header.to_owned(),
                header_line: line_number,
                sequence: String::new(),
                terminal_stop_seen: false,
                last_sequence_line: line_number,
            });
        } else {
            let record = current.as_mut().ok_or_else(|| YarpError::MalformedFasta {
                line: line_number,
                record: None,
                message: "sequence text appears before the first header".to_owned(),
            })?;
            append_sequence_line(record, line, line_number)?;
        }
    }

    if let Some(record) = current {
        emit_record(config, record, writer, &mut report)?;
    }
    if report.target_records == 0 {
        return Err(YarpError::MalformedFasta {
            line: line_number,
            record: None,
            message: "the FASTA contains no records".to_owned(),
        });
    }
    writer.flush().map_err(|source| YarpError::OutputWrite {
        stage: "FASTA output flush",
        source,
    })?;
    Ok(report)
}

/// Write a stable, path- and timing-independent processing summary.
///
/// # Errors
///
/// Returns [`YarpError::DiagnosticWrite`] if the sink fails.
pub fn write_report<W: Write>(writer: &mut W, report: ProcessReport) -> Result<(), YarpError> {
    writeln!(
        writer,
        "Processed {} FASTA entries; output records: {}; normalized terminal stops: {}; unchanged decoy proteins: {}; unavoidable peptide identities: {}",
        report.target_records,
        report.output_records,
        report.normalized_terminal_stops,
        report.unchanged_decoy_proteins,
        report.unavoidable_peptide_identities
    )
    .and_then(|()| writer.flush())
    .map_err(|source| YarpError::DiagnosticWrite { source })
}

fn strip_line_ending(line: &mut Vec<u8>) {
    if line.last() == Some(&b'\n') {
        line.pop();
    }
    if line.last() == Some(&b'\r') {
        line.pop();
    }
}

fn validate_header(
    header: &str,
    line: usize,
    config: &GenerationConfig,
    headers: &mut HashSet<String>,
) -> Result<(), YarpError> {
    if header.trim().is_empty() {
        return Err(YarpError::MalformedFasta {
            line,
            record: None,
            message: "the header is empty".to_owned(),
        });
    }
    if header.starts_with(&config.decoy_prefix) {
        return Err(YarpError::MalformedFasta {
            line,
            record: Some(header.to_owned()),
            message: "the input header already has the configured decoy prefix".to_owned(),
        });
    }
    if !headers.insert(header.to_owned()) {
        return Err(YarpError::MalformedFasta {
            line,
            record: Some(header.to_owned()),
            message: "duplicate header".to_owned(),
        });
    }
    Ok(())
}

fn append_sequence_line(
    record: &mut PendingRecord,
    line: &str,
    line_number: usize,
) -> Result<(), YarpError> {
    if line.starts_with(';') {
        return Err(YarpError::MalformedFasta {
            line: line_number,
            record: Some(record.header.clone()),
            message: "comment lines are not accepted".to_owned(),
        });
    }
    let starting_position = record.sequence.len();
    let line_residue_count = line.chars().count();
    for (offset, residue) in line.chars().enumerate() {
        let position = starting_position
            .checked_add(offset)
            .and_then(|value| value.checked_add(1))
            .ok_or_else(|| YarpError::MalformedFasta {
                line: line_number,
                record: Some(record.header.clone()),
                message: "residue position overflow".to_owned(),
            })?;
        if residue == '*' {
            if record.terminal_stop_seen || offset + 1 != line_residue_count {
                return Err(YarpError::MalformedFasta {
                    line: line_number,
                    record: Some(record.header.clone()),
                    message: "only one terminal stop marker is accepted".to_owned(),
                });
            }
            record.terminal_stop_seen = true;
            record.sequence.push(residue);
        } else if record.terminal_stop_seen {
            return Err(YarpError::MalformedFasta {
                line: line_number,
                record: Some(record.header.clone()),
                message: "sequence text follows a terminal stop marker".to_owned(),
            });
        } else if is_supported_residue(residue) {
            record.sequence.push(residue);
        } else {
            return Err(YarpError::InvalidResidue {
                line: line_number,
                record: record.header.clone(),
                position,
                residue,
            });
        }
    }
    record.last_sequence_line = line_number;
    Ok(())
}

fn emit_record<W: Write>(
    config: &GenerationConfig,
    mut record: PendingRecord,
    writer: &mut W,
    report: &mut ProcessReport,
) -> Result<(), YarpError> {
    let normalized_terminal_stop = record.terminal_stop_seen;
    if normalized_terminal_stop {
        record.sequence.pop();
    }
    if record.sequence.is_empty() {
        return Err(YarpError::MalformedFasta {
            line: record.last_sequence_line.max(record.header_line),
            record: Some(record.header),
            message: "the sequence is empty after normalization".to_owned(),
        });
    }
    let decoy = generate_decoy(&record.sequence, config)?;
    let mut output = String::with_capacity(
        record.header.len()
            + config.decoy_prefix.len()
            + record.sequence.len().saturating_mul(2)
            + 8,
    );
    output.push('>');
    output.push_str(&record.header);
    output.push('\n');
    output.push_str(&record.sequence);
    output.push('\n');
    output.push('>');
    output.push_str(&config.decoy_prefix);
    output.push_str(&record.header);
    output.push('\n');
    output.push_str(&decoy.sequence);
    output.push('\n');
    writer
        .write_all(output.as_bytes())
        .map_err(|source| YarpError::OutputWrite {
            stage: "target/decoy record pair",
            source,
        })?;

    report.target_records =
        report
            .target_records
            .checked_add(1)
            .ok_or_else(|| YarpError::Generation {
                peptide: record.sequence.clone(),
                message: "record counter overflow".to_owned(),
            })?;
    report.output_records =
        report
            .output_records
            .checked_add(2)
            .ok_or_else(|| YarpError::Generation {
                peptide: record.sequence.clone(),
                message: "output-record counter overflow".to_owned(),
            })?;
    if normalized_terminal_stop {
        report.normalized_terminal_stops = report
            .normalized_terminal_stops
            .checked_add(1)
            .ok_or_else(|| YarpError::Generation {
                peptide: record.sequence.clone(),
                message: "normalization counter overflow".to_owned(),
            })?;
    }
    if record.sequence == decoy.sequence {
        report.unchanged_decoy_proteins = report
            .unchanged_decoy_proteins
            .checked_add(1)
            .ok_or_else(|| YarpError::Generation {
                peptide: record.sequence.clone(),
                message: "unchanged-protein counter overflow".to_owned(),
            })?;
    }
    report.unavoidable_peptide_identities = report
        .unavoidable_peptide_identities
        .checked_add(decoy.unavoidable_peptide_identities)
        .ok_or_else(|| YarpError::Generation {
            peptide: record.sequence,
            message: "peptide-collision counter overflow".to_owned(),
        })?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use std::io::{self, Cursor, Write};

    use super::{process_fasta, write_report, ProcessReport};
    use crate::config::{DecoyMethod, GenerationConfig, Protease};

    fn config() -> GenerationConfig {
        GenerationConfig {
            decoy_method: DecoyMethod::Reverse,
            decoy_prefix: "DECOY_".to_owned(),
            seed: 1337,
            protease: Protease::Trypsin,
            num_shuffles: 1,
        }
    }

    #[test]
    fn parses_multiline_crlf_and_normalizes_one_terminal_stop() {
        let mut input = Cursor::new(b">one description\r\nAKA\r\nAPK*\r\n".as_slice());
        let mut output = Vec::new();
        let report =
            process_fasta(&config(), &mut input, &mut output).expect("valid FASTA should process");
        let text = String::from_utf8(output).expect("YARP output is UTF-8");
        assert!(text.starts_with(">one description\nAKAAPK\n>DECOY_one description\n"));
        assert_eq!(report.target_records, 1);
    }

    #[test]
    fn rejects_sequence_before_header() {
        let mut input = Cursor::new(b"PEPTIDE\n".as_slice());
        let error = process_fasta(&config(), &mut input, &mut Vec::new())
            .expect_err("sequence-only input must fail");
        assert!(error.to_string().contains("before the first header"));

        let mut invalid_config = config();
        invalid_config.num_shuffles = 0;
        let mut otherwise_valid = Cursor::new(b">one\nAK\n".as_slice());
        assert!(process_fasta(&invalid_config, &mut otherwise_valid, &mut Vec::new()).is_err());
    }

    #[test]
    fn rejects_duplicate_headers() {
        let mut input = Cursor::new(b">same\nAK\n>same\nAR\n".as_slice());
        let error = process_fasta(&config(), &mut input, &mut Vec::new())
            .expect_err("duplicate headers must fail");
        assert!(error.to_string().contains("duplicate header"));
    }

    #[test]
    fn rejects_lowercase_and_ambiguity_codes() {
        for sequence in ["PEPtIDE", "PEPXIDE"] {
            let fasta = format!(">bad\n{sequence}\n");
            let mut input = Cursor::new(fasta.as_bytes());
            assert!(process_fasta(&config(), &mut input, &mut Vec::new()).is_err());
        }
    }

    #[test]
    fn rejects_sequence_on_a_line_after_a_terminal_stop() {
        let mut input = Cursor::new(b">bad\nPEPTIDE*\nK\n".as_slice());
        let error = process_fasta(&config(), &mut input, &mut Vec::new())
            .expect_err("a terminal stop must end the complete record");
        assert!(error.to_string().contains("follows a terminal stop"));
    }

    #[test]
    fn rejects_invalid_utf8_without_panicking() {
        let bytes = [b'>', b'x', b'\n', 0xff, b'\n'];
        let mut input = Cursor::new(bytes);
        let error = process_fasta(&config(), &mut input, &mut Vec::new())
            .expect_err("invalid UTF-8 must fail");
        assert!(error.to_string().contains("UTF-8"));
    }

    struct FailingWriter {
        remaining: usize,
    }

    impl Write for FailingWriter {
        fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
            if self.remaining == 0 {
                return Err(io::Error::new(
                    io::ErrorKind::BrokenPipe,
                    "injected failure",
                ));
            }
            let written = buffer.len().min(self.remaining);
            self.remaining -= written;
            Ok(written)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    #[test]
    fn propagates_mid_record_writer_failure() {
        let mut input = Cursor::new(b">one\nPEPTIDEK\n".as_slice());
        let mut output = FailingWriter { remaining: 5 };
        let error = process_fasta(&config(), &mut input, &mut output)
            .expect_err("injected writer failure must propagate");
        assert!(error.to_string().contains("target/decoy record pair"));
    }

    #[test]
    fn propagates_diagnostic_failure() {
        let mut successful = Vec::new();
        write_report(&mut successful, ProcessReport::default())
            .expect("an in-memory diagnostic sink should succeed");
        assert!(successful.starts_with(b"Processed 0 FASTA entries"));

        let error = write_report(
            &mut FailingWriter { remaining: 0 },
            ProcessReport::default(),
        )
        .expect_err("injected diagnostic failure must propagate");
        assert!(error.to_string().contains("diagnostics"));
    }
}

use std::error::Error as StdError;
use std::fmt;
use std::io;
use std::path::PathBuf;
use std::str::Utf8Error;

/// Error returned by YARP library operations.
// The project prefix makes the public error type unambiguous to API consumers.
#[allow(clippy::module_name_repetitions)]
#[derive(Debug)]
pub enum YarpError {
    /// A command-line or generation option is invalid.
    Configuration {
        /// Actionable validation message.
        message: String,
    },
    /// The input FASTA could not be opened.
    InputOpen {
        /// Input path being opened or inspected.
        path: PathBuf,
        /// Underlying filesystem error.
        source: io::Error,
    },
    /// The input path does not resolve to a regular file.
    InputNotRegular {
        /// Input path that did not resolve to a regular file.
        path: PathBuf,
    },
    /// Reading the input failed at the indicated one-based line.
    InputRead {
        /// One-based line at or immediately after the failed read.
        line: usize,
        /// Underlying reader error.
        source: io::Error,
    },
    /// A FASTA line is not valid UTF-8.
    InvalidUtf8 {
        /// One-based line containing invalid bytes.
        line: usize,
        /// UTF-8 decoder error.
        source: Utf8Error,
    },
    /// The FASTA structure violates the documented contract.
    MalformedFasta {
        /// One-based line where validation failed.
        line: usize,
        /// Header text when a record has been identified.
        record: Option<String>,
        /// Actionable structural failure description.
        message: String,
    },
    /// A protein sequence contains a residue outside the approved alphabet.
    InvalidResidue {
        /// One-based source line.
        line: usize,
        /// Header text for the invalid record.
        record: String,
        /// One-based residue position within the record.
        position: usize,
        /// Rejected character.
        residue: char,
    },
    /// Serializing FASTA output failed.
    OutputWrite {
        /// Logical serialization stage that failed.
        stage: &'static str,
        /// Underlying writer error.
        source: io::Error,
    },
    /// Writing a diagnostic summary failed.
    DiagnosticWrite {
        /// Underlying diagnostic-writer error.
        source: io::Error,
    },
    /// Opening or writing the explicitly requested log failed.
    Logging {
        /// Explicitly requested log path.
        path: PathBuf,
        /// Underlying log I/O error.
        source: io::Error,
    },
    /// Decoy generation could not preserve a required invariant.
    Generation {
        /// Minimal peptide context needed to diagnose the failure.
        peptide: String,
        /// Actionable generation failure description.
        message: String,
    },
    /// Fixed-unit fragment-mass accumulation overflowed.
    MassOverflow {
        /// Peptide whose fixed-unit accumulation overflowed.
        peptide: String,
    },
}

impl fmt::Display for YarpError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Configuration { message } => {
                write!(formatter, "invalid configuration: {message}")
            }
            Self::InputOpen { path, source } => {
                write!(
                    formatter,
                    "cannot open input '{}': {source}",
                    path.display()
                )
            }
            Self::InputNotRegular { path } => {
                write!(
                    formatter,
                    "input '{}' is not a regular file",
                    path.display()
                )
            }
            Self::InputRead { line, source } => {
                write!(formatter, "failed reading FASTA near line {line}: {source}")
            }
            Self::InvalidUtf8 { line, .. } => {
                write!(formatter, "FASTA line {line} is not valid UTF-8")
            }
            Self::MalformedFasta {
                line,
                record,
                message,
            } => {
                if let Some(record) = record {
                    write!(
                        formatter,
                        "malformed FASTA at line {line}, record '{record}': {message}"
                    )
                } else {
                    write!(formatter, "malformed FASTA at line {line}: {message}")
                }
            }
            Self::InvalidResidue {
                line,
                record,
                position,
                residue,
            } => write!(
                formatter,
                "invalid residue '{residue}' at line {line}, record '{record}', position {position}"
            ),
            Self::OutputWrite { stage, source } => {
                write!(formatter, "failed writing {stage}: {source}")
            }
            Self::DiagnosticWrite { source } => {
                write!(formatter, "failed writing diagnostics: {source}")
            }
            Self::Logging { path, source } => {
                write!(
                    formatter,
                    "failed writing log '{}': {source}",
                    path.display()
                )
            }
            Self::Generation { peptide, message } => {
                write!(
                    formatter,
                    "cannot generate decoy for peptide '{peptide}': {message}"
                )
            }
            Self::MassOverflow { peptide } => {
                write!(formatter, "fragment mass overflow for peptide '{peptide}'")
            }
        }
    }
}

impl StdError for YarpError {
    fn source(&self) -> Option<&(dyn StdError + 'static)> {
        match self {
            Self::InputOpen { source, .. }
            | Self::InputRead { source, .. }
            | Self::OutputWrite { source, .. }
            | Self::DiagnosticWrite { source }
            | Self::Logging { source, .. } => Some(source),
            Self::InvalidUtf8 { source, .. } => Some(source),
            Self::Configuration { .. }
            | Self::InputNotRegular { .. }
            | Self::MalformedFasta { .. }
            | Self::InvalidResidue { .. }
            | Self::Generation { .. }
            | Self::MassOverflow { .. } => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use std::error::Error;
    use std::io;

    use super::YarpError;

    fn injected_io_error() -> io::Error {
        io::Error::new(io::ErrorKind::Other, "injected error")
    }

    #[test]
    fn source_exposes_only_wrapped_errors() {
        let with_io_sources = [
            YarpError::InputOpen {
                path: "input.fasta".into(),
                source: injected_io_error(),
            },
            YarpError::InputRead {
                line: 2,
                source: injected_io_error(),
            },
            YarpError::OutputWrite {
                stage: "test output",
                source: injected_io_error(),
            },
            YarpError::DiagnosticWrite {
                source: injected_io_error(),
            },
            YarpError::Logging {
                path: "yarp.log".into(),
                source: injected_io_error(),
            },
        ];
        for error in &with_io_sources {
            assert!(error.source().is_some());
        }

        let invalid_bytes = std::hint::black_box([0xff]);
        let utf8_error =
            std::str::from_utf8(&invalid_bytes).expect_err("0xff is not valid standalone UTF-8");
        let invalid_utf8 = YarpError::InvalidUtf8 {
            line: 3,
            source: utf8_error,
        };
        assert!(invalid_utf8.source().is_some());

        let without_sources = [
            YarpError::Configuration {
                message: "invalid".to_owned(),
            },
            YarpError::InputNotRegular {
                path: "directory".into(),
            },
            YarpError::MalformedFasta {
                line: 1,
                record: None,
                message: "invalid".to_owned(),
            },
            YarpError::InvalidResidue {
                line: 2,
                record: "protein".to_owned(),
                position: 1,
                residue: 'X',
            },
            YarpError::Generation {
                peptide: "PEPTIDE".to_owned(),
                message: "invalid".to_owned(),
            },
            YarpError::MassOverflow {
                peptide: "PEPTIDE".to_owned(),
            },
        ];
        for error in &without_sources {
            assert!(error.source().is_none());
        }
        assert_eq!(
            without_sources[5].to_string(),
            "fragment mass overflow for peptide 'PEPTIDE'"
        );
    }
}

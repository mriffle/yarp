#![forbid(unsafe_code)]
#![deny(
    clippy::expect_used,
    clippy::panic,
    clippy::unwrap_used,
    clippy::wildcard_enum_match_arm
)]

use std::fs::File;
use std::io::{self, BufReader, BufWriter, Write};
use std::process::ExitCode;

use clap::Parser;
use yarp::{
    process_fasta, Config, GenerationConfig, ProcessReport, YarpError, ALGORITHM_VERSION,
    SCORING_VERSION,
};

fn main() -> ExitCode {
    let config = match Config::try_parse() {
        Ok(config) => config,
        Err(error) => {
            let success = error.exit_code() == 0;
            if let Err(print_error) = error.print() {
                eprintln!("failed to print command-line help: {print_error}");
                return ExitCode::FAILURE;
            }
            return if success {
                ExitCode::SUCCESS
            } else {
                ExitCode::FAILURE
            };
        }
    };

    match run(&config) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("Error: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run(config: &Config) -> Result<(), YarpError> {
    let generation = GenerationConfig::try_from(config)?;
    let input = File::open(&config.fasta_file).map_err(|source| YarpError::InputOpen {
        path: config.fasta_file.clone(),
        source,
    })?;
    let metadata = input.metadata().map_err(|source| YarpError::InputOpen {
        path: config.fasta_file.clone(),
        source,
    })?;
    if !metadata.is_file() {
        return Err(YarpError::InputNotRegular {
            path: config.fasta_file.clone(),
        });
    }
    if config.log_file.as_ref() == Some(&config.fasta_file) {
        return Err(YarpError::Configuration {
            message: "--log-file must not name the input FASTA".to_owned(),
        });
    }
    let mut log = if let Some(path) = &config.log_file {
        Some(BufWriter::new(File::create(path).map_err(|source| {
            YarpError::Logging {
                path: path.clone(),
                source,
            }
        })?))
    } else {
        None
    };

    let mut reader = BufReader::new(input);
    let stdout = io::stdout();
    let mut output = BufWriter::new(stdout.lock());
    let report = process_fasta(&generation, &mut reader, &mut output)?;

    if let (Some(path), Some(log)) = (&config.log_file, log.as_mut()) {
        write_diagnostics(log, &generation, report).map_err(|source| YarpError::Logging {
            path: path.clone(),
            source,
        })?;
    }
    let stderr = io::stderr();
    let mut diagnostics = stderr.lock();
    write_diagnostics(&mut diagnostics, &generation, report)
        .map_err(|source| YarpError::DiagnosticWrite { source })?;
    Ok(())
}

fn write_diagnostics<W: Write>(
    writer: &mut W,
    config: &GenerationConfig,
    report: ProcessReport,
) -> io::Result<()> {
    writeln!(
        writer,
        "yarp v{}; algorithm={}; scoring={}; method={:?}; protease={:?}; seed={}; shuffles={}",
        env!("CARGO_PKG_VERSION"),
        ALGORITHM_VERSION,
        SCORING_VERSION,
        config.decoy_method,
        config.protease,
        config.seed,
        config.num_shuffles
    )?;
    writeln!(
        writer,
        "Processed {} FASTA entries; output records: {}; normalized terminal stops: {}; unchanged decoy proteins: {}; unavoidable peptide identities: {}",
        report.target_records,
        report.output_records,
        report.normalized_terminal_stops,
        report.unchanged_decoy_proteins,
        report.unavoidable_peptide_identities
    )?;
    writer.flush()
}

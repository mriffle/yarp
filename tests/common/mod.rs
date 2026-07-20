use std::collections::BTreeMap;
use std::ffi::OsStr;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

use proptest::prelude::*;
use tempfile::TempDir;
use yarp::{DecoyMethod, GenerationConfig, Protease};

const PROCESS_TIMEOUT: Duration = Duration::from_secs(30);

pub fn config(method: DecoyMethod) -> GenerationConfig {
    GenerationConfig {
        decoy_method: method,
        decoy_prefix: "DECOY_".to_owned(),
        seed: 1337,
        protease: Protease::Trypsin,
        num_shuffles: 20,
    }
}

pub fn run_cli<I, S>(working_directory: &Path, arguments: I) -> Output
where
    I: IntoIterator<Item = S>,
    S: AsRef<OsStr>,
{
    let mut child = Command::new(env!("CARGO_BIN_EXE_yarp"))
        .args(arguments)
        .current_dir(working_directory)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the compiled yarp test binary should start");
    let deadline = Instant::now() + PROCESS_TIMEOUT;
    loop {
        if child
            .try_wait()
            .expect("the yarp child status should remain queryable")
            .is_some()
        {
            return child
                .wait_with_output()
                .expect("completed yarp output should be readable");
        }
        if Instant::now() >= deadline {
            let _ = child.kill();
            let _ = child.wait();
            panic!("yarp test process exceeded its 30-second deadline");
        }
        thread::sleep(Duration::from_millis(10));
    }
}

pub fn temporary_fasta(contents: &[u8]) -> (TempDir, PathBuf) {
    let directory = tempfile::tempdir().expect("a temporary test directory should be available");
    let path = directory.path().join("input file.fasta");
    fs::write(&path, contents).expect("the temporary FASTA should be writable");
    (directory, path)
}

pub fn stdout_text(output: &Output) -> &str {
    std::str::from_utf8(&output.stdout).expect("successful FASTA stdout should be UTF-8")
}

pub fn stderr_text(output: &Output) -> &str {
    std::str::from_utf8(&output.stderr).expect("diagnostic stderr should be UTF-8")
}

/// Parse YARP's normalized, one-sequence-line FASTA serialization independently.
pub fn parse_normalized_fasta(contents: &str) -> Result<Vec<(String, String)>, String> {
    let lines: Vec<_> = contents.lines().collect();
    if lines.is_empty() || lines.len() % 2 != 0 {
        return Err("normalized FASTA must contain header/sequence line pairs".to_owned());
    }
    let mut records = Vec::with_capacity(lines.len() / 2);
    for pair in lines.chunks_exact(2) {
        let header = pair[0]
            .strip_prefix('>')
            .filter(|value| !value.is_empty())
            .ok_or_else(|| "normalized FASTA header is missing or empty".to_owned())?;
        let sequence = pair[1];
        if sequence.is_empty()
            || sequence.starts_with('>')
            || sequence.chars().any(char::is_whitespace)
        {
            return Err("normalized FASTA sequence is malformed".to_owned());
        }
        records.push((header.to_owned(), sequence.to_owned()));
    }
    Ok(records)
}

pub fn residue_counts(sequence: &str) -> BTreeMap<u8, usize> {
    let mut counts = BTreeMap::new();
    for residue in sequence.bytes() {
        counts
            .entry(residue)
            .and_modify(|count| *count += 1)
            .or_insert(1);
    }
    counts
}

pub fn reference_tryptic_segments(sequence: &str) -> Vec<&str> {
    if sequence.is_empty() {
        return Vec::new();
    }
    let bytes = sequence.as_bytes();
    let mut result = Vec::new();
    let mut start = 0;
    for (index, &residue) in bytes.iter().enumerate() {
        let next = bytes.get(index + 1).copied();
        if matches!(residue, b'K' | b'R') && next != Some(b'P') {
            let end = index + 1;
            result.push(&sequence[start..end]);
            start = end;
        }
    }
    if start < sequence.len() {
        result.push(&sequence[start..]);
    }
    result
}

pub fn valid_sequence_strategy(maximum_length: usize) -> impl Strategy<Value = String> {
    let ordinary_residue = prop::sample::select(vec![
        'A', 'C', 'D', 'E', 'F', 'G', 'H', 'I', 'L', 'M', 'N', 'O', 'Q', 'S', 'T', 'U', 'V', 'W',
        'Y',
    ]);
    let biased_residue = prop_oneof![
        4 => Just('K'),
        4 => Just('R'),
        5 => Just('P'),
        7 => ordinary_residue,
    ];
    prop::collection::vec(biased_residue, 1..=maximum_length)
        .prop_map(|residues| residues.into_iter().collect())
}

pub struct FailingReader {
    contents: io::Cursor<Vec<u8>>,
    fail_after: usize,
    delivered: usize,
}

impl FailingReader {
    pub fn new(contents: &[u8], fail_after: usize) -> Self {
        Self {
            contents: io::Cursor::new(contents.to_vec()),
            fail_after,
            delivered: 0,
        }
    }
}

impl io::Read for FailingReader {
    fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
        if self.delivered >= self.fail_after {
            return Err(io::Error::new(
                io::ErrorKind::Other,
                "injected reader failure",
            ));
        }
        let allowed = buffer.len().min(self.fail_after - self.delivered);
        let count = self.contents.read(&mut buffer[..allowed])?;
        self.delivered += count;
        Ok(count)
    }
}

#[derive(Default)]
pub struct FailingWriter {
    pub bytes: Vec<u8>,
    fail_after: Option<usize>,
    fail_flush: bool,
}

impl FailingWriter {
    pub fn after(byte_count: usize) -> Self {
        Self {
            bytes: Vec::new(),
            fail_after: Some(byte_count),
            fail_flush: false,
        }
    }

    pub fn on_flush() -> Self {
        Self {
            bytes: Vec::new(),
            fail_after: None,
            fail_flush: true,
        }
    }
}

impl io::Write for FailingWriter {
    fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
        if let Some(limit) = self.fail_after {
            if self.bytes.len() >= limit {
                return Err(io::Error::new(
                    io::ErrorKind::BrokenPipe,
                    "injected writer failure",
                ));
            }
            let accepted = buffer.len().min(limit - self.bytes.len());
            self.bytes.extend_from_slice(&buffer[..accepted]);
            Ok(accepted)
        } else {
            self.bytes.extend_from_slice(buffer);
            Ok(buffer.len())
        }
    }

    fn flush(&mut self) -> io::Result<()> {
        if self.fail_flush {
            Err(io::Error::new(
                io::ErrorKind::BrokenPipe,
                "injected flush failure",
            ))
        } else {
            Ok(())
        }
    }
}

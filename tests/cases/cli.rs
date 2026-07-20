use std::ffi::OsString;
use std::fs;

use tempfile::tempdir;

use crate::common::{run_cli, stderr_text, stdout_text, temporary_fasta};

#[test]
fn help_and_version_are_successful_and_use_package_metadata() {
    let directory = tempdir().expect("a temporary working directory should be available");
    let help = run_cli(directory.path(), ["--help"]);
    assert!(help.status.success());
    assert!(stderr_text(&help).is_empty());
    assert!(stdout_text(&help).contains("Protease-aware target-decoy FASTA generation"));
    assert!(stdout_text(&help).contains("--fasta-file <FILE>"));
    assert!(stdout_text(&help).contains("--log-file <FILE>"));

    let version = run_cli(directory.path(), ["--version"]);
    assert!(version.status.success());
    assert!(stderr_text(&version).is_empty());
    assert_eq!(
        stdout_text(&version),
        format!("yarp {}\n", env!("CARGO_PKG_VERSION"))
    );
}

#[test]
fn no_arguments_and_missing_required_input_fail_without_fasta_output() {
    let directory = tempdir().expect("a temporary working directory should be available");
    let no_arguments = run_cli(directory.path(), std::iter::empty::<&str>());
    assert!(!no_arguments.status.success());
    assert_eq!(no_arguments.status.code(), Some(1));
    assert!(stdout_text(&no_arguments).is_empty());
    assert!(stderr_text(&no_arguments).contains("--fasta-file <FILE>"));

    let missing_required = run_cli(directory.path(), ["--seed", "7"]);
    assert!(!missing_required.status.success());
    assert_eq!(missing_required.status.code(), Some(1));
    assert!(stdout_text(&missing_required).is_empty());
    assert!(stderr_text(&missing_required).contains("--fasta-file <FILE>"));
}

#[test]
fn missing_and_nonregular_input_paths_fail_contextually() {
    let directory = tempdir().expect("a temporary working directory should be available");
    let missing_path = directory.path().join("missing.fasta");
    let missing = run_cli(
        directory.path(),
        [
            OsString::from("--fasta-file"),
            missing_path.into_os_string(),
        ],
    );
    assert!(!missing.status.success());
    assert_eq!(missing.status.code(), Some(1));
    assert!(stdout_text(&missing).is_empty());
    assert!(stderr_text(&missing).contains("cannot open input"));
    assert!(stderr_text(&missing).contains("missing.fasta"));

    let directory_argument = run_cli(
        directory.path(),
        [
            OsString::from("--fasta-file"),
            directory.path().as_os_str().to_owned(),
        ],
    );
    assert!(!directory_argument.status.success());
    assert_eq!(directory_argument.status.code(), Some(1));
    assert!(stdout_text(&directory_argument).is_empty());
    assert!(stderr_text(&directory_argument).contains("is not a regular file"));
}

#[test]
fn invalid_cli_values_are_rejected_cleanly() {
    let (directory, input) = temporary_fasta(b">one\nACDK\n");
    for extra_arguments in [
        vec!["--num-shuffles", "0"],
        vec!["--num-shuffles", "-1"],
        vec!["--num-shuffles", "not-a-number"],
        vec!["--num-shuffles", "100001"],
        vec!["--decoy-prefix", ""],
        vec!["--decoy-prefix", "BAD PREFIX"],
        vec!["--decoy-prefix", ">BAD"],
        vec!["--decoy-method", "unknown"],
        vec!["--protease", "unknown"],
    ] {
        let mut arguments = vec![OsString::from("--fasta-file"), input.as_os_str().to_owned()];
        arguments.extend(extra_arguments.into_iter().map(OsString::from));
        let output = run_cli(directory.path(), arguments);
        assert!(
            !output.status.success(),
            "invalid arguments unexpectedly succeeded: {}",
            stdout_text(&output)
        );
        assert!(stdout_text(&output).is_empty());
        assert!(!stderr_text(&output).is_empty());
        assert!(!stderr_text(&output).contains("panicked"));
    }
}

#[test]
fn reverse_accepts_shuffle_options_but_ignores_them() {
    let (directory, input) = temporary_fasta(b">one\nACDEK\n");
    let baseline = run_cli(
        directory.path(),
        [
            OsString::from("--fasta-file"),
            input.as_os_str().to_owned(),
            OsString::from("--decoy-method"),
            OsString::from("reverse"),
        ],
    );
    let extremes = run_cli(
        directory.path(),
        [
            OsString::from("--fasta-file"),
            input.as_os_str().to_owned(),
            OsString::from("--decoy-method"),
            OsString::from("reverse"),
            OsString::from("--seed"),
            OsString::from(u64::MAX.to_string()),
            OsString::from("--num-shuffles"),
            OsString::from("100000"),
        ],
    );
    assert!(baseline.status.success());
    assert!(extremes.status.success());
    assert_eq!(baseline.stdout, extremes.stdout);
}

#[test]
fn read_only_input_needs_no_implicit_log_and_explicit_log_is_optional() {
    let directory = tempdir().expect("a temporary working directory should be available");
    let input_directory = directory.path().join("read-only input");
    fs::create_dir(&input_directory).expect("the input directory should be creatable");
    let input = input_directory.join("data.fasta");
    fs::write(&input, b">one\nACDK\n").expect("the input fixture should be writable initially");

    let original_file_permissions = fs::metadata(&input)
        .expect("input metadata should be readable")
        .permissions();
    let mut file_permissions = original_file_permissions.clone();
    file_permissions.set_readonly(true);
    fs::set_permissions(&input, file_permissions)
        .expect("the input should be made read-only for the test");
    let original_directory_permissions = fs::metadata(&input_directory)
        .expect("input-directory metadata should be readable")
        .permissions();
    make_directory_read_only(&input_directory);

    let without_log = run_cli(
        directory.path(),
        [OsString::from("--fasta-file"), input.as_os_str().to_owned()],
    );
    let log_path = directory.path().join("explicit diagnostics.log");
    let with_log = run_cli(
        directory.path(),
        [
            OsString::from("--fasta-file"),
            input.as_os_str().to_owned(),
            OsString::from("--log-file"),
            log_path.as_os_str().to_owned(),
        ],
    );

    fs::set_permissions(&input_directory, original_directory_permissions)
        .expect("temporary directory permissions should be restorable");
    fs::set_permissions(&input, original_file_permissions)
        .expect("temporary input permissions should be restorable");

    assert!(without_log.status.success());
    assert!(with_log.status.success());
    assert_eq!(without_log.stdout, with_log.stdout);
    let log = fs::read_to_string(log_path).expect("the requested log should be written");
    assert_eq!(log, stderr_text(&with_log));
    let input_entries = fs::read_dir(input_directory)
        .expect("the restored input directory should be readable")
        .count();
    assert_eq!(
        input_entries, 1,
        "no adjacent implicit log should be created"
    );
}

#[test]
fn requested_log_failure_is_reported_on_stderr() {
    let (directory, input) = temporary_fasta(b">one\nACDK\n");
    let output = run_cli(
        directory.path(),
        [
            OsString::from("--fasta-file"),
            input.as_os_str().to_owned(),
            OsString::from("--log-file"),
            directory.path().as_os_str().to_owned(),
        ],
    );
    assert!(!output.status.success());
    assert!(stdout_text(&output).is_empty());
    assert!(stderr_text(&output).contains("failed writing log"));
}

#[test]
fn input_cannot_be_reused_as_the_log_sink_and_is_not_truncated() {
    let original = b">one\nACDK\n";
    let (directory, input) = temporary_fasta(original);
    let output = run_cli(
        directory.path(),
        [
            OsString::from("--fasta-file"),
            input.as_os_str().to_owned(),
            OsString::from("--log-file"),
            input.as_os_str().to_owned(),
        ],
    );
    assert_eq!(output.status.code(), Some(1));
    assert!(stdout_text(&output).is_empty());
    assert!(stderr_text(&output).contains("must not name the input FASTA"));
    assert_eq!(
        fs::read(input).expect("the rejected input/log file should remain readable"),
        original
    );
}

#[cfg(unix)]
fn make_directory_read_only(path: &std::path::Path) {
    use std::os::unix::fs::PermissionsExt;

    fs::set_permissions(path, fs::Permissions::from_mode(0o555))
        .expect("the input directory should be made read-only");
}

#[cfg(not(unix))]
fn make_directory_read_only(_path: &std::path::Path) {}

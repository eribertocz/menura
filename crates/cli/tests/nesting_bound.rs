//! E0A-2.4 on every platform (CI-3.2): `menura` reads a model at the nesting bound and reports
//! its diagnostic, whatever the stack of the process's main thread.

#![expect(
    clippy::disallowed_types,
    reason = "A2: the test runs the command-line wrapper as a process"
)]

use std::error::Error;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use serde_json::Value;

/// The main-thread stack, in KiB, the command runs under on Unix: below the 0.9 MiB a debug
/// build needs for the nesting bound, as the 1 MiB main thread of Windows is.
const SMALL_MAIN_STACK_KIB: u32 = 768;

fn nesting_bound(file: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../conformance/models/e0-read-nesting-bound-001")
        .join(file)
}

/// Runs `binary validate` on the nesting-bound model, with a small main-thread stack on Unix.
fn validate(binary: &str) -> std::io::Result<Output> {
    let model = nesting_bound("model.yaml");
    let schema = nesting_bound("catalog-schema.json");
    let mut command = if cfg!(unix) {
        let mut shell = Command::new("sh");
        shell
            .arg("-c")
            .arg(format!(
                "ulimit -s {SMALL_MAIN_STACK_KIB} && exec \"$0\" \"$@\""
            ))
            .arg(binary);
        shell
    } else {
        Command::new(binary)
    };
    command
        .arg("validate")
        .arg("--model")
        .arg(model)
        .arg("--catalog-schema")
        .arg(schema);
    command.output()
}

fn assert_nesting_diagnostic(output: &Output) -> Result<(), Box<dyn Error>> {
    assert_eq!(
        output.status.code(),
        Some(1),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    let report: Value = serde_json::from_slice(&output.stdout)?;
    assert_eq!(
        report.get("errors").and_then(Value::as_array).map(Vec::len),
        Some(1),
        "{report}"
    );
    assert_eq!(
        report.pointer("/errors/0/code"),
        Some(&Value::from("E0B-04"))
    );
    assert_eq!(
        report.pointer("/errors/0/location/pointer"),
        Some(&Value::from("/nesting"))
    );
    Ok(())
}

#[test]
fn e0a_2_4_the_cli_reports_a_model_at_the_nesting_bound() -> Result<(), Box<dyn Error>> {
    assert_nesting_diagnostic(&validate(env!("CARGO_BIN_EXE_menura"))?)
}

#[test]
fn e0a_2_4_the_alias_reports_a_model_at_the_nesting_bound() -> Result<(), Box<dyn Error>> {
    assert_nesting_diagnostic(&validate(env!("CARGO_BIN_EXE_semantic-compiler"))?)
}

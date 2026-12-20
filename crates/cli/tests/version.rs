//! ARC-5.11: `menura --version` writes `menura <version>` and exits `0`; `--version` with any
//! other argument is a usage error.

#![cfg(test)]
#![expect(
    clippy::disallowed_types,
    reason = "A2: the test runs the command-line wrapper as a process"
)]

use std::process::{Command, Output, Stdio};

/// The workspace version (`Cargo.toml`, `[workspace.package]`).
const VERSION: &str = env!("CARGO_PKG_VERSION");

fn run(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_menura"))
        .args(arguments)
        .stdin(Stdio::null())
        .output()
        .unwrap()
}

#[test]
fn arc_5_11_version_writes_the_program_and_the_workspace_version() {
    let output = run(&["--version"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout.clone()).unwrap(),
        format!("menura {VERSION}\n")
    );
    assert!(output.stderr.is_empty(), "{output:?}");
}

#[test]
fn arc_5_11_version_with_another_argument_is_a_usage_error() {
    let lines: [&[&str]; 4] = [
        &["--version", "validate"],
        &["validate", "--version"],
        &["--version", "--version"],
        &["--version", "--model", "model.yaml"],
    ];
    for line in lines {
        let output = run(line);
        assert_eq!(output.status.code(), Some(2), "{line:?}: {output:?}");
        assert!(output.stdout.is_empty(), "{line:?}: {output:?}");
        assert!(!output.stderr.is_empty(), "{line:?}: {output:?}");
    }
}

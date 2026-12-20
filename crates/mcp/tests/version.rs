//! ARC-5.11: `menura-mcp --version` writes `menura-mcp <version>` and exits `0` without reading
//! standard input; `--version` with any other argument is a usage error.

#![cfg(test)]
#![expect(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "A2: the test runs the server as a process and gives it a deadline"
)]

use std::process::{Command, Output, Stdio};
use std::thread;
use std::time::{Duration, Instant};

/// The workspace version (`Cargo.toml`, `[workspace.package]`).
const VERSION: &str = env!("CARGO_PKG_VERSION");

/// How long the server may take to answer `--version`.
const DEADLINE: Duration = Duration::from_secs(20);

/// Runs `menura-mcp` with `arguments` and a standard input that stays open, so a server that
/// reads it would not end: it is killed after [`DEADLINE`] and the test fails.
fn run(arguments: &[&str]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_menura-mcp"))
        .args(arguments)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let input = child.stdin.take();
    let start = Instant::now();
    while child.try_wait().unwrap().is_none() {
        if start.elapsed() > DEADLINE {
            child.kill().unwrap();
            panic!("menura-mcp {arguments:?} read standard input instead of ending");
        }
        thread::sleep(Duration::from_millis(20));
    }
    drop(input);
    child.wait_with_output().unwrap()
}

#[test]
fn arc_5_11_mcp_version_writes_the_program_and_the_workspace_version() {
    let output = run(&["--version"]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    assert_eq!(
        String::from_utf8(output.stdout.clone()).unwrap(),
        format!("menura-mcp {VERSION}\n")
    );
    assert!(output.stderr.is_empty(), "{output:?}");
}

#[test]
fn arc_5_11_mcp_version_with_another_argument_is_a_usage_error() {
    for line in [&["--version", "--version"][..], &["--version", "extra"][..]] {
        let output = run(line);
        assert_eq!(output.status.code(), Some(2), "{line:?}: {output:?}");
        assert!(output.stdout.is_empty(), "{line:?}: {output:?}");
        assert!(!output.stderr.is_empty(), "{line:?}: {output:?}");
    }
}

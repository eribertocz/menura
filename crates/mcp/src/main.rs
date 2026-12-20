//! `menura-mcp`: the MCP server over standard input and output (ARC-6.1, ARC-6.6). It reads
//! one JSON-RPC message per line and writes each answer as one line; it writes nothing else to
//! standard output and opens no file or network connection. Its lines end with a line feed
//! only, on every platform (PLT-1.4). `menura-mcp --version` writes its version instead and
//! reads nothing (ARC-5.11).

#![forbid(unsafe_code)]

use std::ffi::OsString;
use std::io::{self, Write};
use std::process::ExitCode;

/// The flag that asks for the version (ARC-5.11).
const VERSION_FLAG: &str = "--version";

/// The line `--version` writes: the program name and the workspace version (ARC-5.11).
const VERSION_LINE: &str = concat!("menura-mcp ", env!("CARGO_PKG_VERSION"), "\n");

/// The exit status of a command line that cannot run (ARC-5.11, ARC-5.4).
const CANNOT_RUN: u8 = 2;

#[expect(
    clippy::disallowed_methods,
    reason = "ARC-5.11: the server reads its arguments for `--version`, and nothing else of the environment"
)]
fn main() -> ExitCode {
    let arguments: Vec<OsString> = std::env::args_os().skip(1).collect();
    if arguments.iter().any(|argument| argument == VERSION_FLAG) {
        return version(&arguments);
    }
    match serve() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("menura-mcp: {error}");
            ExitCode::FAILURE
        }
    }
}

/// Writes the version when `--version` is the only argument; with any other argument it is a
/// usage error (ARC-5.11).
fn version(arguments: &[OsString]) -> ExitCode {
    if arguments.len() != 1 {
        eprintln!("menura-mcp: `{VERSION_FLAG}` takes no other argument");
        return ExitCode::from(CANNOT_RUN);
    }
    let mut output = io::stdout().lock();
    match output
        .write_all(VERSION_LINE.as_bytes())
        .and_then(|()| output.flush())
    {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("menura-mcp: cannot write standard output: {error}");
            ExitCode::from(CANNOT_RUN)
        }
    }
}

/// Answers every message of standard input until it ends (ARC-6.6). Each answer is written as
/// bytes and ends with one line feed, never a carriage return, on every platform (PLT-1.4).
fn serve() -> io::Result<()> {
    menura_mcp::serve(&mut io::stdin().lock(), &mut io::stdout().lock())
}

//! Command-line wrapper around the core, without compilation logic of its own (A4).
//!
//! `semantic-compiler` is the former name of `menura`, kept as an alias with the same
//! arguments and results through major version 1, until 2.0.0 (CON-0.5).

#![forbid(unsafe_code)]

mod arguments;
mod command_thread;
mod files;
mod run;
mod usage;

use std::process::ExitCode;

fn main() -> ExitCode {
    command_thread::run_on_command_thread()
}

//! The command line of `menura` and of its alias `semantic-compiler` (CON-0.5): it reads its
//! files as bytes, calls `core`, and writes the output document as JSON on standard output
//! (ARC-5.4 to ARC-5.10). Both binaries run this function, so they give the same results.

#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "A2: the command-line wrapper is the only crate allowed to use I/O, the environment and the clock"
)]

mod compile;
mod describe;
mod log_record;
mod migrate;
mod model;

use std::ffi::OsString;
use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::process::ExitCode;

use crate::arguments::{Command, UsageError, parse};
use crate::files::HandleFiles;
use crate::usage::USAGE;
use menura_core::{
    CompileErrorDocument, Handle, LoadOptions, OutputError, document_json, load, parse_load_options,
};

/// The line `--version` writes: the program name and the workspace version (ARC-5.11). The
/// alias `semantic-compiler` gives the same results as `menura` (CON-0.5), so it writes it too.
const VERSION_LINE: &str = concat!("menura ", env!("CARGO_PKG_VERSION"), "\n");

/// The exit status of a command that cannot run (ARC-5.4).
const CANNOT_RUN: u8 = 2;

/// Runs the command line of the process and returns its exit status (ARC-5.4).
pub(crate) fn run() -> ExitCode {
    let arguments: Vec<OsString> = std::env::args_os().skip(1).collect();
    let outcome = match parse(&arguments) {
        Ok(Command::Help) => {
            return write_bytes(USAGE.as_bytes()).map_or_else(
                |UsageError(message)| cannot_run(&message),
                |()| ExitCode::SUCCESS,
            );
        }
        Ok(Command::Version) => {
            return write_bytes(VERSION_LINE.as_bytes()).map_or_else(
                |UsageError(message)| cannot_run(&message),
                |()| ExitCode::SUCCESS,
            );
        }
        Ok(Command::Validate(files)) => model::run_validate(&files),
        Ok(Command::Compile(files)) => compile::run_compile(&files),
        Ok(Command::Explain(files)) => compile::run_explain(&files),
        Ok(Command::Describe(files)) => describe::run_describe(&files),
        Ok(Command::IntegrityChecks(files)) => describe::run_integrity_checks(&files),
        Ok(Command::Dependencies(files)) => model::run_dependencies(&files),
        Ok(Command::Migrate(files)) => migrate::run_migrate(&files),
        Ok(Command::Diff(files)) => model::run_diff(&files),
        Err(UsageError(message)) => return cannot_run(&format!("{message}\n\n{USAGE}")),
    };
    outcome.unwrap_or_else(|UsageError(message)| cannot_run(&message))
}

/// The load options of the file at `path`, or the defaults when no file is given (ARC-5.5).
fn load_options(path: Option<&Path>) -> Result<LoadOptions, UsageError> {
    match path {
        Some(path) => Ok(parse_load_options(&read(path)?)?),
        None => Ok(LoadOptions::default()),
    }
}

/// What loading a model gives the CLI: its handle, or its compile error (ARC-5.6).
enum Loaded {
    Handle(Box<Handle>),
    Error(CompileErrorDocument),
}

/// Loads the model at `model` against the catalog schema at `catalog_schema`, with the
/// catalog state at `catalog_state` when given.
fn load_model(
    model: &Path,
    catalog_schema: &Path,
    catalog_state: Option<&Path>,
    options: &LoadOptions,
) -> Result<Loaded, UsageError> {
    let (model, catalog_schema) = (read(model)?, read(catalog_schema)?);
    let catalog_state = catalog_state.map(read).transpose()?;
    Ok(
        match load(&model, &catalog_schema, catalog_state.as_deref(), options) {
            Ok(handle) => Loaded::Handle(Box::new(handle)),
            Err(error) => Loaded::Error(error),
        },
    )
}

/// Loads the handle of `files` with their load options (ARC-5.7, ARC-5.8).
fn load_handle(files: &HandleFiles) -> Result<Loaded, UsageError> {
    let options = load_options(files.load_options.as_deref())?;
    load_model(
        &files.model,
        &files.catalog_schema,
        files.catalog_state.as_deref(),
        &options,
    )
}

/// Writes `text`, an output document, and a line feed on standard output and returns `status`
/// (ARC-5.4, PLT-1.4).
fn write_document(
    text: Result<String, OutputError>,
    status: ExitCode,
) -> Result<ExitCode, UsageError> {
    let mut text = text.map_err(|error| UsageError(error.to_string()))?;
    text.push('\n');
    write_bytes(text.as_bytes())?;
    Ok(status)
}

/// Writes `bytes` on standard output exactly as given: a line feed is never translated, on
/// any platform (PLT-1.4).
fn write_bytes(bytes: &[u8]) -> Result<(), UsageError> {
    let mut output = io::stdout().lock();
    output
        .write_all(bytes)
        .and_then(|()| output.flush())
        .map_err(|error| UsageError(format!("cannot write standard output: {error}")))
}

/// Writes `error`, a compile error, and returns `1` (ARC-5.4).
fn write_error(error: &CompileErrorDocument) -> Result<ExitCode, UsageError> {
    write_document(document_json(error), ExitCode::FAILURE)
}

/// The bytes of the file at `path`, unchanged.
fn read(path: &Path) -> Result<Vec<u8>, UsageError> {
    fs::read(path).map_err(|error| UsageError(format!("cannot read `{}`: {error}", path.display())))
}

/// Writes `message` on standard error as one JSON Lines record (ARC-5.4) and returns the exit
/// status `2`. A record that cannot be written changes nothing: the status is still `2`.
fn cannot_run(message: &str) -> ExitCode {
    let line = log_record::record(log_record::now(), &format!("menura: {message}"));
    let mut error = io::stderr().lock();
    let _ignored = error
        .write_all(line.as_bytes())
        .and_then(|()| error.flush());
    ExitCode::from(CANNOT_RUN)
}

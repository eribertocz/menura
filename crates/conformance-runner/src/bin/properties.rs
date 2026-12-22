//! `properties <conformance-directory> [--seed <seed>] [--count <count>]`: the property tests
//! T6 and T7 (CI-7.1, CI-7.4). Replays the failure corpus `conformance/properties/` first
//! (T10), then checks the `count` input sets generated from `seed` (T9; 256 from seed `1` by
//! default). Every failure is printed with its property, its seed and input-set index or its
//! corpus entry, and its first error code, never with the input itself (THR-5.3); any failure
//! exits `1`.
//!
//! `properties <conformance-directory> --write <seed> <index> <directory>` writes the documents
//! of one generated input set and its `input.json` to `directory`, to reproduce a failure
//! locally or to add it to the corpus.

#![forbid(unsafe_code)]
#![allow(
    clippy::disallowed_methods,
    reason = "A2: like the command-line wrapper, the property tests read their arguments and \
              write the documents they are asked for"
)]

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use menura_conformance_runner::properties::check::Property;
use menura_conformance_runner::properties::corpus::{INPUT_FILE, entries};
use menura_conformance_runner::properties::run::{Origin, Summary, check_input_set, run_generated};
use menura_conformance_runner::properties::{generate, render};

const USAGE: &str = "usage: properties <conformance-directory> [--seed <seed>] [--count <count>]\n       \
                     properties <conformance-directory> --write <seed> <index> <directory>";

/// The properties this binary checks; T8 is checked by `determinism`.
const CHECKED: [Property; 2] = [Property::Security, Property::PolicyNodes];

enum Mode {
    Check {
        seed: u64,
        count: u64,
    },
    Write {
        seed: u64,
        index: u64,
        directory: PathBuf,
    },
}

fn main() -> ExitCode {
    let arguments: Vec<OsString> = std::env::args_os().skip(1).collect();
    let Some((conformance, mode)) = parse(&arguments) else {
        eprintln!("{USAGE}");
        return ExitCode::from(2);
    };
    let result = match mode {
        Mode::Check { seed, count } => check(&conformance, seed, count),
        Mode::Write {
            seed,
            index,
            directory,
        } => write(seed, index, &directory).map(|()| true),
    };
    match result {
        Ok(true) => ExitCode::SUCCESS,
        Ok(false) => ExitCode::FAILURE,
        Err(error) => {
            eprintln!("properties: {error}");
            ExitCode::from(2)
        }
    }
}

fn parse(arguments: &[OsString]) -> Option<(PathBuf, Mode)> {
    let (directory, flags) = arguments.split_first()?;
    let flags: Vec<&str> = flags
        .iter()
        .map(|flag| flag.to_str())
        .collect::<Option<_>>()?;
    let mode = match flags.as_slice() {
        ["--write", seed, index, directory] => Mode::Write {
            seed: seed.parse().ok()?,
            index: index.parse().ok()?,
            directory: PathBuf::from(directory),
        },
        rest => {
            let (mut seed, mut count) = (1, 256);
            for pair in rest.chunks(2) {
                match pair {
                    ["--seed", value] => seed = value.parse().ok()?,
                    ["--count", value] => count = value.parse().ok()?,
                    _ => return None,
                }
            }
            Mode::Check { seed, count }
        }
    };
    Some((PathBuf::from(directory), mode))
}

/// Replays the corpus, then checks the generated input sets; prints every failure and a
/// summary, and tells whether there is none.
fn check(conformance: &Path, seed: u64, count: u64) -> Result<bool, String> {
    let mut summary = Summary::default();
    for property in CHECKED {
        let corpus = entries(conformance, property.folder()).map_err(|error| error.to_string())?;
        for entry in corpus {
            check_input_set(
                &entry.input,
                &Origin::Entry(entry.name),
                &[property],
                &mut summary,
            );
        }
    }
    let replayed = summary.plans + summary.errors.values().sum::<usize>();
    summary.absorb(run_generated(seed, count, &CHECKED));
    for finding in &summary.findings {
        println!("{finding}");
    }
    let errors: Vec<String> = summary
        .errors
        .iter()
        .map(|(code, number)| format!("{code} {number}"))
        .collect();
    println!(
        "T6, T7: {replayed} corpus entries replayed, {count} input sets of seed {seed}; \
         {} plans, stopped with [{}]; {} failures",
        summary.plans,
        errors.join(", "),
        summary.findings.len()
    );
    Ok(summary.findings.is_empty())
}

/// Writes the documents and the `input.json` of input set `index` of `seed` to `directory`.
fn write(seed: u64, index: u64, directory: &Path) -> Result<(), String> {
    let input = generate(seed, index);
    let documents = render(&input);
    let failed = |error: std::io::Error| format!("`{}`: {error}", directory.display());
    std::fs::create_dir_all(directory).map_err(failed)?;
    for (name, text) in documents.files() {
        std::fs::write(directory.join(name), text).map_err(failed)?;
    }
    let json = serde_json::to_string_pretty(&input).map_err(|error| error.to_string())?;
    std::fs::write(directory.join(INPUT_FILE), json + "\n").map_err(failed)
}

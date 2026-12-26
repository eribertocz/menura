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
//!
//! `properties <conformance-directory> --differential [--seed <seed>] [--count <count>]
//! [--clickhouse <url>]` runs the generated differential test (CS-4.7) on the `count` input sets
//! of `seed`: the rows of each dialect's plan are compared with the oracle's, on `DuckDB` and,
//! with `--clickhouse`, on that server. Every divergence is printed with its seed and input-set
//! index only (THR-5.3); any divergence exits `1`.

#![forbid(unsafe_code)]
#![allow(
    clippy::disallowed_methods,
    reason = "A2: like the command-line wrapper, the property tests read their arguments and \
              write the documents they are asked for"
)]
#![allow(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    reason = "Q2: the panic lints bind the library crates; this crate is test tooling, never \
              shipped, whose failures stop a check run"
)]

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::ExitCode;

use menura_conformance_runner::clickhouse::ClickhouseServer;
use menura_conformance_runner::properties::check::Property;
use menura_conformance_runner::properties::corpus::{INPUT_FILE, entries};
use menura_conformance_runner::properties::differential_run::run_differential;
use menura_conformance_runner::properties::run::{Origin, Summary, check_input_set, run_generated};
use menura_conformance_runner::properties::{generate, render};

const USAGE: &str = "usage: properties <conformance-directory> [--seed <seed>] [--count <count>]\n       \
                     properties <conformance-directory> --write <seed> <index> <directory>\n       \
                     properties <conformance-directory> --differential [--seed <seed>] \
                     [--count <count>] [--clickhouse <url>]";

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
    Differential {
        seed: u64,
        count: u64,
        clickhouse: Option<String>,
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
        Mode::Differential {
            seed,
            count,
            clickhouse,
        } => differential(seed, count, clickhouse.as_deref()),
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
        ["--differential", rest @ ..] => differential_mode(rest)?,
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

/// The differential mode of the flags after `--differential`.
fn differential_mode(flags: &[&str]) -> Option<Mode> {
    let (mut seed, mut count, mut clickhouse) = (1, 256, None);
    for pair in flags.chunks(2) {
        match pair {
            ["--seed", value] => seed = value.parse().ok()?,
            ["--count", value] => count = value.parse().ok()?,
            ["--clickhouse", url] => clickhouse = Some((*url).to_owned()),
            _ => return None,
        }
    }
    Some(Mode::Differential {
        seed,
        count,
        clickhouse,
    })
}

/// Runs the generated differential test; prints every divergence and a summary, and tells
/// whether there is none.
fn differential(seed: u64, count: u64, clickhouse: Option<&str>) -> Result<bool, String> {
    let server = clickhouse.map(ClickhouseServer::new).transpose()?;
    let summary = run_differential(seed, count, server.as_ref());
    for divergence in &summary.divergences {
        println!("{divergence}");
    }
    let dialects = if server.is_some() {
        "DuckDB and ClickHouse"
    } else {
        "DuckDB"
    };
    println!(
        "CS-4.7: {count} input sets of seed {seed} on {dialects}; {} agreed, {} declined by the \
         oracle, {} not compiled, {} declined by ClickHouse; {} divergences",
        summary.agreed,
        summary.declined,
        summary.not_compiled,
        summary.clickhouse_declined,
        summary.divergences.len()
    );
    Ok(summary.divergences.is_empty())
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

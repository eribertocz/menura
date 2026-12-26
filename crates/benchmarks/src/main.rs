//! The benchmark binary (R4).
//!
//! - `wall-clock`: the R1 and R2 measures of R6, and R10.
//! - `instructions <baseline>`: the Callgrind counts, the R3 sweep and the R7 regression check
//!   against the baseline file.
//! - `write-baseline <baseline>`: the Callgrind counts and the R3 sweep, written to the
//!   baseline file instead of compared with it (R7: only a pull request that names the cause
//!   may do this).
//! - `scenario <name> <compilations>`: one scenario, run under Callgrind by the two commands
//!   above.
//! - `sweep`: the model-size sweep of R8, two Callgrind processes per size (M(f) and L(16f)),
//!   with the checks of R9, R12 and R14.
//! - `memory`: three native processes per size and R11 on their peak memory: the one that only
//!   loads M(f), the one that makes every call on M(f), and the one that compiles the lattice
//!   query on L(16f).
//! - `load-run <f>`, `sweep-run <f>` and `lattice-run <f>`: the processes of one size, run by
//!   the two commands above: `load` alone, every call on M(f), or the lattice query on L(16f);
//!   each prints its measures and its peak resident set size.
//!
//! Exit status `0` when every check passes, `1` when a check fails, `2` when the benchmarks
//! cannot run.

#![forbid(unsafe_code)]
#![allow(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "R4: test tooling like the conformance runner; the binary reads its arguments, \
              reads and writes the baseline file and runs Valgrind"
)]
#![allow(
    clippy::arithmetic_side_effects,
    clippy::indexing_slicing,
    reason = "Q2: the panic lints bind the library crates; this crate is test tooling, never \
              shipped, whose failures stop a check run"
)]

use std::path::{Path, PathBuf};
use std::process::ExitCode;

use menura_benchmarks::{
    BenchmarkError, InstructionCounts, Report, SweepScope, SweepSize, instruction_report,
    memory_report, peak_resident_bytes, run_scenario, run_sweep_calls, sweep_report,
    wall_clock_report,
};

fn main() -> ExitCode {
    let arguments: Vec<String> = std::env::args().skip(1).collect();
    match run(&arguments) {
        Ok(None) => ExitCode::SUCCESS,
        Ok(Some(report)) => {
            print!("{}", report.render());
            for failure in &report.failures {
                eprintln!("{failure}");
            }
            if report.failures.is_empty() {
                ExitCode::SUCCESS
            } else {
                ExitCode::from(1)
            }
        }
        Err(error) => {
            eprintln!("{error}");
            ExitCode::from(2)
        }
    }
}

fn run(arguments: &[String]) -> Result<Option<Report>, BenchmarkError> {
    let words: Vec<&str> = arguments.iter().map(String::as_str).collect();
    match words.as_slice() {
        ["wall-clock"] => wall_clock_report().map(Some),
        ["instructions", baseline] => {
            let text = std::fs::read_to_string(baseline)
                .map_err(|error| BenchmarkError::Io(format!("cannot read {baseline}: {error}")))?;
            let baseline = InstructionCounts::parse(&text)?;
            let (report, _) = count(Some(&baseline))?;
            Ok(Some(report))
        }
        ["write-baseline", baseline] => {
            let (report, counts) = count(None)?;
            std::fs::write(baseline, counts.render())
                .map_err(|error| BenchmarkError::Io(format!("cannot write {baseline}: {error}")))?;
            Ok(Some(report))
        }
        ["sweep"] => sweep_report(&executable()?, &output_directory()?).map(Some),
        ["memory"] => memory_report(&executable()?).map(Some),
        ["sweep-run", factor] => sweep_process(factor, SweepScope::ModelCalls),
        ["lattice-run", factor] => sweep_process(factor, SweepScope::LatticeCalls),
        ["load-run", factor] => sweep_process(factor, SweepScope::LoadOnly),
        ["scenario", name, compilations] => {
            let compilations = compilations
                .parse()
                .map_err(|_| BenchmarkError::Usage(format!("not a count: {compilations}")))?;
            run_scenario(name, compilations).map(|()| None)
        }
        _ => Err(BenchmarkError::Usage(
            "usage: menura-benchmarks wall-clock | instructions <baseline> | write-baseline <baseline> | scenario <name> <compilations> | sweep | memory | sweep-run <f> | load-run <f> | lattice-run <f>".to_owned(),
        )),
    }
}

/// The process of one size of the sweep: makes the calls of `scope` and prints their measures
/// and its peak resident set size.
fn sweep_process(factor: &str, scope: SweepScope) -> Result<Option<Report>, BenchmarkError> {
    let run = run_sweep_calls(size(factor)?, scope)?;
    print!("{}", run.render(Some(peak_resident_bytes()?)));
    Ok(None)
}

fn count(
    baseline: Option<&InstructionCounts>,
) -> Result<(Report, InstructionCounts), BenchmarkError> {
    instruction_report(&executable()?, &output_directory()?, baseline)
}

fn executable() -> Result<PathBuf, BenchmarkError> {
    std::env::current_exe()
        .map_err(|error| BenchmarkError::Io(format!("cannot find the benchmark binary: {error}")))
}

fn size(factor: &str) -> Result<SweepSize, BenchmarkError> {
    factor
        .parse()
        .ok()
        .and_then(SweepSize::of_factor)
        .ok_or_else(|| BenchmarkError::Usage(format!("not a sweep size (1, 2, 4, 10): {factor}")))
}

fn output_directory() -> Result<PathBuf, BenchmarkError> {
    let directory = Path::new("target").join("callgrind");
    std::fs::create_dir_all(&directory).map_err(|error| {
        BenchmarkError::Io(format!("cannot create {}: {error}", directory.display()))
    })?;
    Ok(directory)
}

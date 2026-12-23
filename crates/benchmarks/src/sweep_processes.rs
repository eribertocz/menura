//! Runs the sweep processes of each model size, one for M(f) and one for L(16f): under
//! Callgrind for the instruction counts of R9, and natively for the peak memory of R11.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::callgrind::total_instructions;
use crate::error::BenchmarkError;
use crate::measured::{BOUNDARY_PATTERN, MEASURED_PATTERN};
use crate::model_shape::SweepSize;
use crate::sweep_calls::SweepScope;
use crate::sweep_run::SweepRun;

/// The run of one size under Callgrind, with the instructions of each call, in call order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CountedRun {
    /// What the process printed.
    pub run: SweepRun,
    /// The instructions of each call of `run.outcomes`, at the same position.
    pub instructions: Vec<u64>,
}

/// Runs the process of `size` and `scope` (`executable sweep-run <f>` or
/// `executable lattice-run <f>`) under Callgrind, collecting only inside the measured calls and
/// writing one dump after each, in `directory` (R9).
///
/// # Errors
///
/// [`BenchmarkError::Io`] when Valgrind cannot be run, fails, or writes fewer dumps than calls.
pub fn count_sweep(
    executable: &Path,
    size: SweepSize,
    scope: SweepScope,
    directory: &Path,
) -> Result<CountedRun, BenchmarkError> {
    let output_file = directory.join(format!(
        "{}-{:02}.callgrind",
        scope.command(),
        size.factor()
    ));
    remove_dumps(&output_file)?;
    let output = Command::new("valgrind")
        .arg("--tool=callgrind")
        .arg(format!("--callgrind-out-file={}", output_file.display()))
        .arg("--quiet")
        .arg("--collect-atstart=no")
        .arg(format!("--toggle-collect={MEASURED_PATTERN}"))
        .arg(format!("--dump-before={BOUNDARY_PATTERN}"))
        .arg(executable)
        .args([scope.command(), &size.factor().to_string()])
        .output()
        .map_err(|error| BenchmarkError::Io(format!("cannot run valgrind: {error}")))?;
    let run = child_run(&output, &format!("valgrind {}", scope.command()), size)?.0;
    let instructions = (1..=run.outcomes.len())
        .map(|part| dump_total(&dump_path(&output_file, part)))
        .collect::<Result<Vec<u64>, BenchmarkError>>()?;
    Ok(CountedRun { run, instructions })
}

/// Runs the process of `size` and `scope` natively (`executable load-run <f>`,
/// `executable sweep-run <f>` or `executable lattice-run <f>`) and returns its run and its peak resident set size in bytes
/// (R11).
///
/// # Errors
///
/// [`BenchmarkError::Io`] when the process cannot be run, fails, or prints no peak.
pub fn measure_memory(
    executable: &Path,
    size: SweepSize,
    scope: SweepScope,
) -> Result<(SweepRun, u64), BenchmarkError> {
    let output = Command::new(executable)
        .args([scope.command(), &size.factor().to_string()])
        .output()
        .map_err(|error| BenchmarkError::Io(format!("cannot run the memory process: {error}")))?;
    let (run, peak) = child_run(&output, scope.command(), size)?;
    let peak =
        peak.ok_or_else(|| BenchmarkError::Io(format!("{} printed no peak", scope.command())))?;
    Ok((run, peak))
}

fn child_run(
    output: &std::process::Output,
    what: &str,
    size: SweepSize,
) -> Result<(SweepRun, Option<u64>), BenchmarkError> {
    if !output.status.success() {
        return Err(BenchmarkError::Io(format!(
            "{what} failed on M({}): {}: {}",
            size.factor(),
            output.status,
            String::from_utf8_lossy(&output.stderr).trim()
        )));
    }
    SweepRun::parse(&String::from_utf8_lossy(&output.stdout))
}

/// The file of the dump numbered `part` (from 1) of the Callgrind output `file`.
fn dump_path(file: &Path, part: usize) -> PathBuf {
    let mut name = file.as_os_str().to_owned();
    name.push(format!(".{part}"));
    PathBuf::from(name)
}

fn dump_total(path: &Path) -> Result<u64, BenchmarkError> {
    let text = std::fs::read_to_string(path)
        .map_err(|error| BenchmarkError::Io(format!("cannot read {}: {error}", path.display())))?;
    total_instructions(&text)
        .ok_or_else(|| BenchmarkError::Io(format!("no total in {}", path.display())))
}

/// Removes the dumps a previous run left next to `file`, so that each dump read is this run's.
fn remove_dumps(file: &Path) -> Result<(), BenchmarkError> {
    let mut part = 1;
    loop {
        let path = dump_path(file, part);
        if !path.exists() {
            return Ok(());
        }
        std::fs::remove_file(&path).map_err(|error| {
            BenchmarkError::Io(format!("cannot remove {}: {error}", path.display()))
        })?;
        part += 1;
    }
}

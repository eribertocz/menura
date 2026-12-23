//! The reports of the model-size sweep (R8, R9, R12, R14) and of the memory budget (R11).
//!
//! Every call of R8 runs at every size, and a failing R9, R11 or R14 check fails the build,
//! except R9 on the instructions of the lattice query, which R9 reports (see
//! [`SweepCall::instructions_are_checked`]). Until the per-handle index
//! (#953), R12 is reported without failing; #953 turns it on in `r12_check`.

use std::collections::BTreeMap;
use std::path::Path;

use crate::error::BenchmarkError;
use crate::model_shape::SweepSize;
use crate::report::Report;
use crate::sweep_calls::{SweepCall, SweepScope};
use crate::sweep_processes::{CountedRun, count_sweep, measure_memory};
use crate::sweep_targets::{r9_range_passes, r9_step_passes, r11_budget, r11_passes, r12_passes};

/// What the sweep measured for one call at one size.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SweepMeasure {
    /// Its instruction count, for that call alone (R9).
    pub instructions: u64,
    /// The byte length of its `sql`; `None` for `load`.
    pub sql_bytes: Option<usize>,
}

/// The measures of the sweep, by call and size.
pub type SweepMeasures = BTreeMap<(SweepCall, SweepSize), SweepMeasure>;

/// Runs two Callgrind processes per size, one for M(f) and one for L(16f), all at once, and
/// checks the measures (see [`sweep_checks`]). Each process counts only its own calls, so
/// running them together changes no count; it keeps the sweep within the time of the largest
/// size.
///
/// # Errors
///
/// The errors of running the processes.
pub fn sweep_report(executable: &Path, directory: &Path) -> Result<Report, BenchmarkError> {
    let processes: Vec<(SweepSize, SweepScope)> = SweepSize::ALL
        .into_iter()
        .flat_map(|size| SweepScope::MEASURED.map(|scope| (size, scope)))
        .collect();
    let runs: Vec<Result<CountedRun, BenchmarkError>> = std::thread::scope(|threads| {
        let workers: Vec<_> = processes
            .iter()
            .map(|&(size, scope)| {
                threads.spawn(move || count_sweep(executable, size, scope, directory))
            })
            .collect();
        workers
            .into_iter()
            .map(|worker| {
                worker.join().unwrap_or_else(|_| {
                    Err(BenchmarkError::Io(
                        "a sweep process thread stopped".to_owned(),
                    ))
                })
            })
            .collect()
    });
    let mut measures = SweepMeasures::new();
    for ((size, _), counted) in processes.into_iter().zip(runs) {
        let counted = counted?;
        for (outcome, instructions) in counted.run.outcomes.iter().zip(counted.instructions) {
            let measure = SweepMeasure {
                instructions,
                sql_bytes: outcome.sql_bytes,
            };
            measures.insert((outcome.call, size), measure);
        }
    }
    Ok(sweep_checks(&measures))
}

/// The report of the sweep: each measure, then R9 on each pair of consecutive sizes and on
/// the whole range, for the instructions of every call and the `sql` length of every
/// compilation. A call with no measure or with zero instructions at a size fails the build,
/// and so does a failing check, except R9 on the instructions of a call that
/// [`SweepCall::instructions_are_checked`] excludes, which is reported; the `sql` length of
/// `q16_chain_end` and of the lattice query is the R14 check. R12 is reported.
#[must_use]
pub fn sweep_checks(measures: &SweepMeasures) -> Report {
    let mut report = Report::default();
    for call in SweepCall::ALL {
        for size in SweepSize::ALL {
            coverage_check(&mut report, measures, call, size);
        }
        let instructions = series(measures, call, |measure| Some(measure.instructions));
        growth_checks(
            &mut report,
            call,
            ("instructions", "Ir"),
            &instructions,
            ("R9", call.instructions_are_checked()),
        );
        if call.compiles() {
            let sql = series(measures, call, |measure| {
                measure
                    .sql_bytes
                    .and_then(|bytes| u64::try_from(bytes).ok())
            });
            let rule = if call.sql_length_is_r14() {
                "R14"
            } else {
                "R9"
            };
            growth_checks(
                &mut report,
                call,
                ("sql length", "bytes"),
                &sql,
                (rule, true),
            );
        }
    }
    r12_check(&mut report, measures);
    report
}

/// Fails the build when `call` has no measure at `size` or a count of zero instructions there,
/// since every call runs and is measured at every size.
fn coverage_check(report: &mut Report, measures: &SweepMeasures, call: SweepCall, size: SweepSize) {
    let name = call_at(call, size);
    match measures.get(&(call, size)) {
        None => report.measure("R8", &name, "no measure", false),
        Some(measure) if measure.instructions == 0 => {
            report.measure("R8", &name, "0 Ir", false);
        }
        Some(_) => {}
    }
}

fn call_at(call: SweepCall, size: SweepSize) -> String {
    match call {
        SweepCall::LatticeCount => format!("{} on L({})", call.name(), size.lattice_layers()),
        _ => format!("{} on M({})", call.name(), size.factor()),
    }
}

fn series(
    measures: &SweepMeasures,
    call: SweepCall,
    value: impl Fn(&SweepMeasure) -> Option<u64>,
) -> Vec<(SweepSize, u64)> {
    SweepSize::ALL
        .into_iter()
        .filter_map(|size| {
            measures
                .get(&(call, size))
                .and_then(&value)
                .map(|cost| (size, cost))
        })
        .collect()
}

fn growth_checks(
    report: &mut Report,
    call: SweepCall,
    (what, unit): (&str, &str),
    points: &[(SweepSize, u64)],
    (rule, checked): (&str, bool),
) {
    for (size, cost) in points {
        report.value(
            rule,
            &format!("{what} of {}", call_at(call, *size)),
            &format!("{cost} {unit}"),
        );
    }
    for pair in points.windows(2) {
        let ((f, cost_f), (g, cost_g)) = (pair[0], pair[1]);
        let passed = r9_step_passes((f.factor(), cost_f), (g.factor(), cost_g));
        let name = format!(
            "{what} of {}, M({}) to M({})",
            call.name(),
            f.factor(),
            g.factor()
        );
        let value = format!("{} (limit {})", ratio(cost_g, cost_f), limit(f, g));
        record(report, (rule, &name, &value), passed, checked);
    }
    let first = points.iter().find(|(size, _)| *size == SweepSize::One);
    let last = points.iter().find(|(size, _)| *size == SweepSize::Ten);
    if let (Some((_, cost_1)), Some((_, cost_10))) = (first, last) {
        let name = format!("{what} of {}, M(1) to M(10)", call.name());
        let value = format!("{} (limit x12.00)", ratio(*cost_10, *cost_1));
        let passed = r9_range_passes(*cost_1, *cost_10);
        record(report, (rule, &name, &value), passed, checked);
    }
}

/// Adds a checked measure, or a reported one when `checked` is false.
fn record(
    report: &mut Report,
    (rule, name, value): (&str, &str, &str),
    passed: bool,
    checked: bool,
) {
    if checked {
        report.measure(rule, name, value, passed);
    } else {
        report.reported(rule, name, value, passed);
    }
}

fn r12_check(report: &mut Report, measures: &SweepMeasures) {
    let at = |size| measures.get(&(SweepCall::DimensionOnly, size));
    if let (Some(one), Some(ten)) = (at(SweepSize::One), at(SweepSize::Ten)) {
        let value = format!(
            "{} (limit x1.50)",
            ratio(ten.instructions, one.instructions)
        );
        let passed = r12_passes(one.instructions, ten.instructions);
        report.reported(
            "R12",
            "instructions of q01_dimension_only, M(1) to M(10)",
            &value,
            passed,
        );
    }
}

/// `numerator / denominator` as `x<units>.<hundredths>`, rounded down.
fn times(numerator: u128, denominator: u128) -> String {
    let hundredths = numerator * 100 / denominator.max(1);
    format!("x{}.{:02}", hundredths / 100, hundredths % 100)
}

fn ratio(cost: u64, base: u64) -> String {
    times(u128::from(cost), u128::from(base))
}

/// The R9 limit of the step from `f` to `g`: (g / f) × 1.10.
fn limit(f: SweepSize, g: SweepSize) -> String {
    let widen = |size: SweepSize| u128::try_from(size.factor()).unwrap_or(u128::MAX);
    times(widen(g) * 11, widen(f) * 10)
}

/// Runs three native processes per size and checks their peak resident set size with R11: the
/// process that only loads M(f), the one that makes every call of R8 on M(f), and the one that
/// compiles the lattice query on L(16f), whose budget also counts the JSON of the load's
/// diagnostics.
///
/// # Errors
///
/// The errors of running the processes.
pub fn memory_report(executable: &Path) -> Result<Report, BenchmarkError> {
    let mut report = Report::default();
    for size in SweepSize::ALL {
        for scope in [
            SweepScope::LoadOnly,
            SweepScope::ModelCalls,
            SweepScope::LatticeCalls,
        ] {
            let (run, peak) = measure_memory(executable, size, scope)?;
            let budget = r11_budget(run.budgeted_bytes());
            let value = format!("{} MiB (budget {} MiB)", mebibytes(peak), mebibytes(budget));
            let name = match scope {
                SweepScope::LoadOnly => format!("peak memory of load on M({})", size.factor()),
                SweepScope::ModelCalls => {
                    format!("peak memory of every call on M({})", size.factor())
                }
                SweepScope::LatticeCalls => {
                    format!(
                        "peak memory of the lattice query on L({})",
                        size.lattice_layers()
                    )
                }
            };
            let passed = r11_passes(peak, run.budgeted_bytes());
            report.measure("R11", &name, &value, passed);
        }
    }
    Ok(report)
}

fn mebibytes(bytes: u64) -> u64 {
    bytes / (1024 * 1024)
}

//! One process of the sweep: generates the inputs of one size, then makes each measured call
//! of R8 that runs at that size, once (R9, R11).

use crate::error::BenchmarkError;
use crate::inputs::{ModelInputs, compile_query};
use crate::lattice::{lattice_inputs, lattice_query};
use crate::measured::measure;
use crate::model_shape::{ModelShape, SweepSize};
use crate::queries::{BenchmarkQuery, reference_queries, security_context_document};
use crate::sweep_calls::{SweepCall, SweepScope};

/// What one measured call returned: the byte length of its `sql` for a compilation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CallOutcome {
    /// The call.
    pub call: SweepCall,
    /// The byte length of the plan's `sql`; `None` for `load`.
    pub sql_bytes: Option<usize>,
}

/// The calls of one sweep process and the byte length of the documents it generated.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SweepRun {
    /// One outcome per call made, in call order.
    pub outcomes: Vec<CallOutcome>,
    /// The byte length of the model and catalog schema documents generated (R11).
    pub input_bytes: usize,
    /// The byte length of the JSON of the load's diagnostics, for the process of L(16f); zero
    /// for a process of M(f) (R11).
    pub diagnostics_bytes: usize,
}

impl SweepRun {
    /// The bytes the R11 budget of the process counts: its generated documents and, for
    /// L(16f), the JSON of the load's diagnostics.
    #[must_use]
    pub const fn budgeted_bytes(&self) -> usize {
        self.input_bytes.saturating_add(self.diagnostics_bytes)
    }

    /// The run as the text a sweep process prints: `input_bytes <n>`, `diagnostics_bytes <n>`,
    /// then one line per call,
    /// `<name> <sql bytes>`, with `-` for no `sql`, then `peak_bytes <n>` when `peak` is given.
    #[must_use]
    pub fn render(&self, peak: Option<u64>) -> String {
        let mut lines = vec![
            format!("input_bytes {}", self.input_bytes),
            format!("diagnostics_bytes {}", self.diagnostics_bytes),
        ];
        lines.extend(self.outcomes.iter().map(|outcome| {
            let sql = outcome
                .sql_bytes
                .map_or_else(|| "-".to_owned(), |bytes| bytes.to_string());
            format!("{} {sql}", outcome.call.name())
        }));
        lines.extend(peak.map(|peak| format!("peak_bytes {peak}")));
        lines.push(String::new());
        lines.join("\n")
    }

    /// Reads the text [`SweepRun::render`] writes: the run and the peak, when printed.
    ///
    /// # Errors
    ///
    /// [`BenchmarkError::Io`] for a line that is not in that form.
    pub fn parse(text: &str) -> Result<(Self, Option<u64>), BenchmarkError> {
        let mut run = Self {
            outcomes: Vec::new(),
            input_bytes: 0,
            diagnostics_bytes: 0,
        };
        let mut peak = None;
        for line in text.lines().filter(|line| !line.trim().is_empty()) {
            let malformed = || BenchmarkError::Io(format!("unexpected sweep output: {line}"));
            let (name, value) = line.split_once(' ').ok_or_else(malformed)?;
            let number = || value.parse::<u64>().map_err(|_| malformed());
            match name {
                "input_bytes" => {
                    run.input_bytes = usize::try_from(number()?).map_err(|_| malformed())?;
                }
                "diagnostics_bytes" => {
                    run.diagnostics_bytes = usize::try_from(number()?).map_err(|_| malformed())?;
                }
                "peak_bytes" => peak = Some(number()?),
                _ => {
                    let call = SweepCall::named(name).ok_or_else(malformed)?;
                    let sql_bytes = match value {
                        "-" => None,
                        _ => Some(usize::try_from(number()?).map_err(|_| malformed())?),
                    };
                    run.outcomes.push(CallOutcome { call, sql_bytes });
                }
            }
        }
        Ok((run, peak))
    }
}

/// Generates the inputs of `size` and makes, once each and in order, the calls of
/// [`SweepCall::within`] `scope`: on M(f), or on L(16f) for [`SweepScope::LatticeCalls`]. Only
/// the calls themselves go through the measured function; generating the inputs does not.
///
/// # Errors
///
/// A model that does not load or a query that does not compile to a plan.
pub fn run_sweep_calls(size: SweepSize, scope: SweepScope) -> Result<SweepRun, BenchmarkError> {
    match scope {
        SweepScope::LatticeCalls => run_lattice_calls(size),
        SweepScope::LoadOnly | SweepScope::ModelCalls => run_model_calls(size, scope),
    }
}

/// `load` of M(f), then each reference query of `scope` on it.
fn run_model_calls(size: SweepSize, scope: SweepScope) -> Result<SweepRun, BenchmarkError> {
    let shape = ModelShape::sweep(size);
    let inputs = ModelInputs::of(&shape);
    let queries = reference_queries(&shape);
    let context = security_context_document();
    let handle = measure(|| inputs.load())?;
    let mut outcomes = vec![CallOutcome {
        call: SweepCall::Load,
        sql_bytes: None,
    }];
    for call in SweepCall::within(scope)
        .into_iter()
        .filter(|call| call.compiles())
    {
        let query = query_named(&queries, call.name())?;
        let sql_bytes = measure(|| compile_query(&handle, &query, &context))?;
        outcomes.push(CallOutcome {
            call,
            sql_bytes: Some(sql_bytes),
        });
    }
    Ok(SweepRun {
        outcomes,
        input_bytes: inputs.byte_length(),
        diagnostics_bytes: 0,
    })
}

/// The lattice query on L(16f). Loading the lattice is not a measured call; the JSON of its
/// diagnostics counts in the budget of R11, since the process must load the model to compile
/// it.
fn run_lattice_calls(size: SweepSize) -> Result<SweepRun, BenchmarkError> {
    let inputs = lattice_inputs(size);
    let context = security_context_document();
    let handle = inputs.load()?;
    let warnings: Vec<_> = handle.warnings().collect();
    let diagnostics = serde_json::to_vec(&warnings).map_err(|error| {
        BenchmarkError::Io(format!("cannot write the load's diagnostics: {error}"))
    })?;
    let sql_bytes = measure(|| compile_query(&handle, &lattice_query(), &context))?;
    Ok(SweepRun {
        outcomes: vec![CallOutcome {
            call: SweepCall::LatticeCount,
            sql_bytes: Some(sql_bytes),
        }],
        input_bytes: inputs.byte_length(),
        diagnostics_bytes: diagnostics.len(),
    })
}

fn query_named(queries: &[BenchmarkQuery], name: &str) -> Result<BenchmarkQuery, BenchmarkError> {
    queries
        .iter()
        .find(|query| query.name == name)
        .cloned()
        .ok_or_else(|| BenchmarkError::UnknownScenario(name.to_owned()))
}

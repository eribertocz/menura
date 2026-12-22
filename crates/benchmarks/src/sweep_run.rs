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
}

impl SweepRun {
    /// The run as the text a sweep process prints: `input_bytes <n>`, then one line per call,
    /// `<name> <sql bytes>`, with `-` for no `sql`, then `peak_bytes <n>` when `peak` is given.
    #[must_use]
    pub fn render(&self, peak: Option<u64>) -> String {
        let mut lines = vec![format!("input_bytes {}", self.input_bytes)];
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
/// [`SweepCall::running_at`] within `scope`. Only the calls themselves go through the measured function;
/// generating the inputs does not.
///
/// # Errors
///
/// A model that does not load or a query that does not compile to a plan.
pub fn run_sweep_calls(size: SweepSize, scope: SweepScope) -> Result<SweepRun, BenchmarkError> {
    let calls = SweepCall::running_at(size, scope);
    let shape = ModelShape::sweep(size);
    let inputs = ModelInputs::of(&shape);
    let queries = reference_queries(&shape);
    let lattice = calls
        .contains(&SweepCall::LatticeCount)
        .then(|| lattice_inputs(size));
    let input_bytes = inputs.byte_length() + lattice.as_ref().map_or(0, ModelInputs::byte_length);
    let context = security_context_document();
    let handle = measure(|| inputs.load())?;
    let lattice_handle = lattice.as_ref().map(ModelInputs::load).transpose()?;
    let mut outcomes = vec![CallOutcome {
        call: SweepCall::Load,
        sql_bytes: None,
    }];
    for call in calls.into_iter().filter(|call| call.compiles()) {
        let (handle, query) = match (call, &lattice_handle) {
            (SweepCall::LatticeCount, Some(lattice)) => (lattice, lattice_query()),
            _ => (&handle, query_named(&queries, call.name())?),
        };
        let sql_bytes = measure(|| compile_query(handle, &query, &context))?;
        outcomes.push(CallOutcome {
            call,
            sql_bytes: Some(sql_bytes),
        });
    }
    Ok(SweepRun {
        outcomes,
        input_bytes,
    })
}

fn query_named(queries: &[BenchmarkQuery], name: &str) -> Result<BenchmarkQuery, BenchmarkError> {
    queries
        .iter()
        .find(|query| query.name == name)
        .cloned()
        .ok_or_else(|| BenchmarkError::UnknownScenario(name.to_owned()))
}

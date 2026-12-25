//! The lineage of a query with nested queries (SQN-7.5): a result column's `model_inputs` and
//! `physical_inputs` include those of every nested query it reads, through a column of a
//! derived table or CTE, through a scalar subquery it contains, and through the `WHERE` of its
//! block.
//!
//! The plan of every nested query is spliced into the plan of the block that reads it, so the
//! lineage of the final plan already holds the catalog columns and row policies behind every
//! column; what it cannot see is the model elements a nested query evaluates, such as the
//! metric whose value a column of a derived table holds. They are added here, from the lineage
//! of each nested query.

use std::cmp::Ordering;
use std::collections::BTreeSet;

use menura_contracts::types::compiled_plan::{Lineage, PhysicalInput};
use menura_model::internal_model::{InternalModel, NormalizedName};
use menura_representations::bound_query::{
    BoundDimensionKind, BoundMetric, BoundMetricKind, BoundQuery, MetricPath,
};
use menura_representations::columns::OutputColumn;
use menura_representations::logical_plan::Operation;

use super::blocks::{BlockRead, CompiledBlock};
use crate::compile::InternalError;
use crate::handle::Handle;
use crate::lineage::references::{aggregated_references, normalized_name};
use crate::lineage::{ApplicableSets, LineageInputs, lineage};

/// `entries`, the lineage of the final plan of `block`, with the inputs of the nested queries
/// each column reads (SQN-7.5).
///
/// # Errors
///
/// An [`InternalError`] when the lineage of a nested query cannot be computed.
pub(super) fn with_nested_inputs(
    handle: &Handle,
    block: &CompiledBlock,
    mut entries: Vec<Lineage>,
) -> Result<Vec<Lineage>, InternalError> {
    if block.reads.is_empty() {
        return Ok(entries);
    }
    let nested = block
        .reads
        .iter()
        .map(|read| nested_entries(handle, read))
        .collect::<Result<Vec<_>, _>>()?;
    let model = handle.model();
    let filtered = filter_datasets(&block.bound);
    for (position, entry) in entries.iter_mut().enumerate() {
        for (read, inner) in block.reads.iter().zip(&nested) {
            for added in read_entries(&block.bound, position, &filtered, read, inner) {
                merge(entry, added, model);
            }
        }
    }
    Ok(entries)
}

/// The lineage of the nested query of `read`, its own nested queries included.
fn nested_entries(handle: &Handle, read: &BlockRead) -> Result<Vec<Lineage>, InternalError> {
    block_entries(handle, &read.block)
}

/// The lineage of `block`, its nested queries included; for a set operation, the column at
/// each position reads the columns at that position in every operand (SQN-7.5).
fn block_entries(handle: &Handle, block: &CompiledBlock) -> Result<Vec<Lineage>, InternalError> {
    let mut operands = block.operands.iter();
    if let Some(first) = operands.next() {
        let mut entries = block_entries(handle, first)?;
        for operand in operands {
            let other = block_entries(handle, operand)?;
            for (entry, added) in entries.iter_mut().zip(&other) {
                merge(entry, added, handle.model());
            }
        }
        return Ok(entries);
    }
    let applicable = ApplicableSets::of(&block.planned);
    let inputs = LineageInputs {
        model: handle.model(),
        catalog: handle.catalog_schema(),
        catalog_index: handle.catalog_index(),
        applicable: &applicable,
    };
    let plan = match block.optimized.operation() {
        Operation::WindowFunctions { input, .. } if !block.windows.is_empty() => input,
        _ => &block.optimized,
    };
    let entries = lineage(plan, &block.bound, inputs)?;
    let mut entries = with_nested_inputs(handle, block, entries)?;
    let windows: Vec<Lineage> = block
        .windows
        .iter()
        .filter_map(|positions| window_entry(&entries, positions, handle.model()))
        .collect();
    entries.extend(windows);
    Ok(entries)
}

/// The lineage of a window column that reads the columns at `positions` of `entries`: their
/// inputs merged (SQN-6.6). `None` when `entries` is empty.
fn window_entry(
    entries: &[Lineage],
    positions: &[usize],
    model: &InternalModel,
) -> Option<Lineage> {
    let mut entry = entries.first()?.clone();
    entry.model_inputs.clear();
    entry.physical_inputs.clear();
    entry.security_policies.clear();
    entry.summary = None;
    for added in positions
        .iter()
        .filter_map(|position| entries.get(*position))
    {
        merge(&mut entry, added, model);
    }
    Some(entry)
}

/// The datasets the `WHERE` of `bound` reads.
fn filter_datasets(bound: &BoundQuery) -> BTreeSet<&NormalizedName> {
    bound
        .filters()
        .iter()
        .flat_map(|filter| &filter.datasets)
        .collect()
}

/// The entries of `inner`, the lineage of the nested query of `read`, that the column at
/// `position` of `bound` reads: every entry when its block's `WHERE` reads the nested query, or
/// when the column reads a scalar subquery or an expression over the nested query; the entry
/// of the column it names otherwise.
fn read_entries<'inner>(
    bound: &BoundQuery,
    position: usize,
    filtered: &BTreeSet<&NormalizedName>,
    read: &BlockRead,
    inner: &'inner [Lineage],
) -> Vec<&'inner Lineage> {
    if filtered.contains(&read.dataset) {
        return inner.iter().collect();
    }
    let dimension = match bound.columns().iter().nth(position) {
        Some(OutputColumn::Dimension(dimension)) => dimension,
        Some(OutputColumn::Metric(metric)) => return metric_entries(metric, read, inner),
        None => return Vec::new(),
    };
    match &dimension.kind {
        BoundDimensionKind::Field { field, .. } if field.dataset == read.dataset => {
            if read.scalar {
                return inner.iter().collect();
            }
            read.fields
                .iter()
                .position(|name| *name == field.field)
                .and_then(|column| inner.get(column))
                .into_iter()
                .collect()
        }
        BoundDimensionKind::Expression { dataset, .. } if *dataset == read.dataset => {
            inner.iter().collect()
        }
        _ => Vec::new(),
    }
}

/// The entries of `inner` that `metric` reads through the metrics of the virtual dataset of
/// `read`: the columns each ordinary aggregate it evaluates reads (SQN-4.1, SQN-7.5).
fn metric_entries<'inner>(
    metric: &BoundMetric,
    read: &BlockRead,
    inner: &'inner [Lineage],
) -> Vec<&'inner Lineage> {
    let names: Vec<NormalizedName> = match &metric.kind {
        BoundMetricKind::Reference(MetricPath::Dataset { dataset, metric })
            if *dataset == read.dataset =>
        {
            vec![metric.clone()]
        }
        BoundMetricKind::Inline(expression) => aggregated_references(expression)
            .into_iter()
            .map(|reference| normalized_name(&reference.name))
            .collect(),
        _ => Vec::new(),
    };
    let mut positions: Vec<usize> = read
        .metric_fields
        .iter()
        .filter(|(name, _)| names.contains(name))
        .flat_map(|(_, positions)| positions.iter().copied())
        .collect();
    positions.sort_unstable();
    positions.dedup();
    positions
        .into_iter()
        .filter_map(|position| inner.get(position))
        .collect()
}

/// Adds the inputs of `added` to `entry`, each once, in the order of PLN-4.4 and PLN-4.5.
fn merge(entry: &mut Lineage, added: &Lineage, model: &InternalModel) {
    let mut model_inputs: Vec<String> = entry
        .model_inputs
        .iter()
        .chain(&added.model_inputs)
        .cloned()
        .collect();
    model_inputs.sort_by(|left, right| compare_inputs(left, right, model));
    model_inputs.dedup();
    entry.model_inputs = model_inputs;
    let physical: BTreeSet<(String, String)> = entry
        .physical_inputs
        .iter()
        .chain(&added.physical_inputs)
        .map(|input| (input.source.clone(), input.column.clone()))
        .collect();
    entry.physical_inputs = physical
        .into_iter()
        .map(|(source, column)| PhysicalInput::new(source, column))
        .collect();
}

/// The order of two `model_inputs` entries (PLN-4.4): fields, then metrics, then
/// relationships, each kind in CON-5 order of its normalized names, a field by its dataset
/// name, then its field name.
fn compare_inputs(left: &str, right: &str, model: &InternalModel) -> Ordering {
    input_key(left, model).cmp(&input_key(right, model))
}

/// The sort key of the `model_inputs` entry `input`: its kind, then its names.
fn input_key<'input>(input: &'input str, model: &InternalModel) -> (u8, &'input str, &'input str) {
    if let Some(path) = input.strip_prefix("field:") {
        let (dataset, field) = field_parts(path, model);
        return (0, dataset, field);
    }
    if let Some(name) = input.strip_prefix("metric:") {
        return (1, name, "");
    }
    (2, input, "")
}

/// The dataset and field names of `path`, written `<dataset>.<field>`: split after the
/// dataset of `model` it starts with, so that a delimited name holding a dot is read whole.
fn field_parts<'path>(path: &'path str, model: &InternalModel) -> (&'path str, &'path str) {
    model
        .parts()
        .datasets
        .iter()
        .find_map(|dataset| {
            let rest = path
                .strip_prefix(dataset.name.as_str())?
                .strip_prefix('.')?;
            dataset
                .field(&NormalizedName::new(rest))
                .map(|_| path.split_at(dataset.name.as_str().len()))
        })
        .map_or((path, ""), |(dataset, field)| {
            (dataset, field.strip_prefix('.').unwrap_or(field))
        })
}

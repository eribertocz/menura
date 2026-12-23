//! The lineage of a compiled plan (PLN-4): one entry per output column, with the model
//! elements, catalog columns, summary and row policies behind it.

mod catalog_column;
mod metrics;
mod names;
pub(crate) mod policies;
mod provenance;
pub(crate) mod references;
mod relationships;
mod scan;
mod semi_additive;
mod walk;

use std::collections::BTreeSet;

use menura_contracts::types::catalog::CatalogSchemaDocument;
use menura_contracts::types::compiled_plan::{Lineage, PhysicalInput};
use menura_model::internal_model::InternalModel;
use menura_representations::bound_query::{BoundDimension, BoundMetric, BoundQuery};
use menura_representations::catalog_index::CatalogIndex;
use menura_representations::columns::OutputColumn;
use menura_representations::logical_plan::PlanNode;

use crate::compile::InternalError;
use metrics::{metrics_read, window_time_dimensions};
use names::{model_inputs, written_name};
pub(crate) use policies::ApplicableSets;
use policies::applied_policies;
use provenance::{NodeLineage, Provenance, Reads};
use scan::{SharedLineage, Sources};

/// An output column of the query.
type QueryColumn = OutputColumn<BoundDimension, BoundMetric>;

/// What the lineage of a plan is computed against.
#[derive(Debug, Clone, Copy)]
pub(crate) struct LineageInputs<'input> {
    /// The model.
    pub(crate) model: &'input InternalModel,
    /// The admitted catalog schema.
    pub(crate) catalog: &'input CatalogSchemaDocument,
    /// Its relations and their columns, indexed once per handle.
    pub(crate) catalog_index: &'input CatalogIndex,
    /// The applicable sets of the plan E4 built (E4-6.13).
    pub(crate) applicable: &'input ApplicableSets,
}

/// The lineage of `plan`, the final optimized plan of `query` (PLN-4.3): one entry per output
/// column, in output order, named after the column, then one per rank output (RNK-6.6).
///
/// # Errors
///
/// An [`InternalError`] when the plan names an element its inputs do not have, or does not
/// output one column per query column and rank output.
pub(crate) fn lineage(
    plan: &PlanNode,
    query: &BoundQuery,
    inputs: LineageInputs<'_>,
) -> Result<Vec<Lineage>, InternalError> {
    let root = root_lineage(plan, inputs)?;
    let columns = plan.schema().columns();
    let outputs: Vec<&QueryColumn> = query.columns().iter().collect();
    if columns.len() != outputs.len() + query.rankings().len() {
        return Err(InternalError::new(
            "core",
            "the plan does not output one column per query column and rank output",
        ));
    }
    let read = |position: usize| -> Result<(&str, &QueryColumn), InternalError> {
        match (columns.get(position), outputs.get(position)) {
            (Some(column), Some(output)) => Ok((column.name.as_str(), *output)),
            _ => Err(InternalError::new(
                "core",
                "a rank output reads a column the plan does not output",
            )),
        }
    };
    let mut entries = Vec::with_capacity(columns.len());
    for (position, column) in columns.iter().enumerate().take(outputs.len()) {
        entries.push(entry(
            &root,
            column.name.as_str(),
            &[read(position)?],
            inputs,
        )?);
    }
    let ranks = columns.iter().skip(outputs.len()).zip(query.rankings());
    for (column, ranking) in ranks {
        let positions = ranking
            .partition_by
            .iter()
            .copied()
            .chain(ranking.order.iter().map(|item| item.column));
        let reads = positions.map(read).collect::<Result<Vec<_>, _>>()?;
        entries.push(entry(&root, column.name.as_str(), &reads, inputs)?);
    }
    Ok(entries)
}

/// Every row policy applied to the rows of `plan`, the final optimized plan, propagated
/// policies included, written and ordered as in PLN-4.7 (PLN-6.6): those of every branch.
///
/// # Errors
///
/// An [`InternalError`] when the plan names an element its inputs do not have.
pub(crate) fn row_policies(
    plan: &PlanNode,
    inputs: LineageInputs<'_>,
) -> Result<Vec<String>, InternalError> {
    let shared = SharedLineage::default();
    let sources = Sources {
        model: inputs.model,
        catalog: inputs.catalog,
        catalog_index: inputs.catalog_index,
        shared: &shared,
    };
    let root = sources.node(plan, None)?;
    let mut reads = root.shared;
    for branch in root.branches {
        reads.absorb(branch);
    }
    Ok(applied_policies(
        &reads.flattened().datasets,
        inputs.applicable,
    ))
}

/// The positions of the branches behind the output column `output` of provenance
/// `provenance` (PLN-4.8): for a dimension, every branch of the plan, those of its context
/// queries included; for a metric, every branch that computes one of its components.
fn behind(root: &NodeLineage, provenance: &Provenance, output: &QueryColumn) -> Vec<usize> {
    match output {
        OutputColumn::Dimension(_) => (0..root.branches.len()).collect(),
        OutputColumn::Metric(_) => provenance.branches.iter().copied().collect(),
    }
}

/// The lineage of the final node of `plan`, each shared node walked once (E4-6.5c).
fn root_lineage(plan: &PlanNode, inputs: LineageInputs<'_>) -> Result<NodeLineage, InternalError> {
    let shared = SharedLineage::default();
    let sources = Sources {
        model: inputs.model,
        catalog: inputs.catalog,
        catalog_index: inputs.catalog_index,
        shared: &shared,
    };
    sources.node(plan, None)
}

/// The catalog columns that `provenance` and the reads of every branch behind it, `shared`,
/// read, each once, in order.
fn physical_inputs(provenance: &Provenance, shared: &Reads) -> Vec<PhysicalInput> {
    provenance
        .catalog_columns
        .iter()
        .chain(&shared.catalog_columns)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .map(|read| PhysicalInput {
            source: read.source.clone(),
            column: read.column.clone(),
        })
        .collect()
}

/// The lineage entry of the output column `name`, over the lineage `root` of the final plan
/// node: that of the query column it holds, or, for a rank output, the union of the entries of
/// the output columns it reads, with the summary of PLN-4.6 over the branches behind them
/// (RNK-6.6). `reads` holds each column read, with its plan name and its query column.
fn entry(
    root: &NodeLineage,
    name: &str,
    reads: &[(&str, &QueryColumn)],
    inputs: LineageInputs<'_>,
) -> Result<Lineage, InternalError> {
    let mut provenance = Provenance::default();
    let mut branches = BTreeSet::new();
    let mut metrics = BTreeSet::new();
    for (column, output) in reads {
        let read = root.columns.get(*column).ok_or_else(|| {
            InternalError::new("core", format!("the plan outputs `{column}` underived"))
        })?;
        branches.extend(behind(root, read, output));
        provenance.absorb(read);
        if let OutputColumn::Metric(metric) = output {
            metrics.extend(metrics_read(metric, inputs.model)?);
        }
    }
    let mut shared = root.shared.clone();
    for branch in branches {
        if let Some(branch_reads) = root.branches.get(branch) {
            shared.absorb(branch_reads.clone());
        }
    }
    let shared = shared.flattened();
    let mut fields = provenance.fields.clone();
    fields.extend(window_time_dimensions(&metrics, inputs.model));
    let mut relationships = provenance.relationships.names();
    relationships.extend(shared.relationships.iter().cloned());
    Ok(Lineage {
        output: name.to_owned(),
        model_inputs: model_inputs(&fields, &metrics, &relationships),
        physical_inputs: physical_inputs(&provenance, &shared),
        summary: shared
            .summary
            .as_ref()
            .map(|summary| written_name(summary).to_owned()),
        security_policies: applied_policies(&shared.datasets, inputs.applicable),
    })
}

//! The rows of a SQL-form query with a join (SQJ-5): every branch reads the same joined rows,
//! the `Scan` of each relation of `FROM` reading its visible rows, the `RelationJoin` of each
//! join in text order, and the `WHERE` filter, then deduplicates them by the identity of its
//! measured instance and aggregates its components; the key branch aggregates the dimension
//! keys alone. Several branches are stitched by the dimension keys (E4-5).

pub(crate) mod explanation;
mod names;
mod policies;
mod rows;
mod semi_additive;
mod steps;

use menura_model::internal_model::Dataset;
use menura_representations::bound_query::{BoundJoins, BoundQuery};
use menura_representations::logical_plan::{AggregateComponent, NamedExpression, PlanNode};
use menura_representations::origin::Origin;
use menura_representations::paths::{Branch, BranchKind, Branches};

use crate::dimensions::at;
use crate::error::{InvariantViolation, PlanError};
use crate::metrics::{PlannedMetric, branch_components};
use crate::nodes::{aggregate, deduplicate};
use crate::query_rows::{ContextShape, RowSources};
use crate::{slice, stitch};
use names::RelationColumns;
use rows::{JoinedRows, SharedRows};

pub(crate) use policies::check_joined_policies;

/// The rows of `query`, whose relations and joins are `joins`, from its `branches`: the plan of
/// each branch up to its `Aggregate`, combined by a `Stitch` from `stitch_origin` when there are
/// several (SQJ-5.1 to SQJ-5.4).
///
/// # Errors
///
/// `ESEC-02` and `EQRY-03` from the row policies, in the order of SQJ-5.7, and an internal
/// error for an input the stages before E4 never produce.
pub(crate) fn joined_rows(
    branches: &Branches,
    query: &BoundQuery,
    joins: &BoundJoins,
    metrics: &[PlannedMetric<'_>],
    sources: &RowSources<'_>,
    stitch_origin: &Origin,
    shape: ContextShape<'_>,
) -> Result<PlanNode, PlanError> {
    let model = sources.model;
    let has_reference_time = query.time().reference_time.is_some();
    let filters = check_joined_policies(
        branches,
        joins,
        model,
        sources.index.policies(),
        sources.security,
        has_reference_time,
    )?;
    let columns = RelationColumns::new(joins, model);
    let components = branches
        .as_slice()
        .iter()
        .map(|branch| moved_components(branch, metrics, &columns, sources))
        .collect::<Result<Vec<_>, _>>()?;
    let rows = JoinedRows {
        query,
        joins,
        branches,
        columns: &columns,
        sources,
        filters: &filters,
    };
    let snapshot_reads = semi_additive::snapshot_reads(branches, metrics, &columns, sources)?;
    let shared = rows.shared(&components, &snapshot_reads)?;
    let mut plans = Vec::new();
    for (branch, components) in branches.as_slice().iter().zip(components) {
        let inputs = BranchInputs {
            branch,
            shared: &shared,
            components,
            metrics,
            shape,
        };
        plans.push(branch_plan(&inputs, &rows, sources)?);
    }
    semi_additive::check_split_snapshots(query, joins, branches, metrics, sources)?;
    stitched(plans, stitch_origin)
}

/// The rows of the branch plans `plans`: the one branch, or their `Stitch` at `origin`.
fn stitched(mut plans: Vec<PlanNode>, origin: &Origin) -> Result<PlanNode, PlanError> {
    match plans.len() {
        0 => Err(slice::no_branch()),
        1 => plans.pop().ok_or_else(slice::no_branch),
        _ => stitch::stitch(plans, origin.clone()),
    }
}

/// One branch to plan over the shared rows.
struct BranchInputs<'input> {
    branch: &'input Branch,
    shared: &'input SharedRows,
    components: Vec<AggregateComponent>,
    metrics: &'input [PlannedMetric<'input>],
    /// What a branch of a context or window query takes before its `Deduplicate` (SQJ-5.9).
    shape: ContextShape<'input>,
}

/// The plan of the branch of `inputs` over its shared rows, up to its `Aggregate`: for a
/// measured instance, `Deduplicate` by the dimension keys and its identity, then the
/// `Aggregate` of its components, or for a semi-additive branch the nodes of E4-7 (SQJ-5.8);
/// in a `period_to_date` context query or a window query, its `ToDate` or `Window` precedes
/// the `Deduplicate`, whose keys then read the period t (SQJ-5.9); for the key branch, the
/// `Aggregate` of the keys alone (SQJ-5.1).
fn branch_plan(
    inputs: &BranchInputs<'_>,
    rows: &JoinedRows<'_>,
    sources: &RowSources<'_>,
) -> Result<PlanNode, PlanError> {
    let BranchInputs { branch, shared, .. } = *inputs;
    let home = slice::home_dataset(branch, sources.model)?;
    let origin = Origin::Model(home.location.clone());
    let keys: Vec<NamedExpression> = shared.keys.clone();
    match branch.kind {
        BranchKind::Relation { position } => {
            measured_plan(inputs, rows, sources, position, home, &origin)
        }
        BranchKind::Keys => aggregate(shared.node.clone(), keys, Vec::new(), &origin),
        BranchKind::Plain | BranchKind::SemiAdditive { .. } => Err(PlanError::invariant(
            InvariantViolation::ContextMetric,
            &origin,
        )),
    }
}

/// The plan of the branch of `inputs`, of the measured instance at `position` whose dataset is
/// `home`: its `ToDate` or `Window` when the query has one (SQJ-5.9), its `Deduplicate`, then
/// its `Aggregate` or the nodes of E4-7 (SQJ-5.8).
fn measured_plan(
    inputs: &BranchInputs<'_>,
    rows: &JoinedRows<'_>,
    sources: &RowSources<'_>,
    position: usize,
    home: &Dataset,
    origin: &Origin,
) -> Result<PlanNode, PlanError> {
    let BranchInputs {
        branch,
        shared,
        metrics,
        ..
    } = *inputs;
    let components = inputs.components.clone();
    let keys = &shared.keys;
    let identity = rows
        .columns
        .identity(position)
        .ok_or_else(|| PlanError::invariant(InvariantViolation::UnknownDataset, origin))?;
    let step = steps::rows_step(&inputs.shape, rows.joins, rows.columns, keys)
        .map_err(|violation| PlanError::invariant(violation, origin))?;
    if let Some(step) = step {
        let repeated = step.node(shared.node.clone(), origin)?;
        let keys = step.keys().to_vec();
        let node = deduplicate(repeated, &keys, identity.clone(), origin.clone());
        return aggregate(node, keys, components, origin);
    }
    let node = deduplicate(shared.node.clone(), keys, identity.clone(), origin.clone());
    match semi_additive::semi_additive_of(branch, metrics) {
        Some(metric) => semi_additive::plan(
            semi_additive::SemiAdditiveRows {
                input: node,
                position,
                home,
                keys,
                components: &components,
            },
            metric,
            rows.query,
            rows.joins,
            rows.columns,
            sources,
        ),
        None => aggregate(node, keys.clone(), components, origin),
    }
}

/// The components of `branch` over the columns of its measured instance: computed over the
/// `Scan` of its dataset, then moved under the prefix of the instance (SQJ-5.1).
fn moved_components(
    branch: &Branch,
    metrics: &[PlannedMetric<'_>],
    columns: &RelationColumns,
    sources: &RowSources<'_>,
) -> Result<Vec<AggregateComponent>, PlanError> {
    let BranchKind::Relation { position } = branch.kind else {
        return Ok(Vec::new());
    };
    let home: &Dataset = slice::home_dataset(branch, sources.model)?;
    let origin = Origin::Model(home.location.clone());
    let fail = |violation| PlanError::invariant(violation, &origin);
    branch_components(branch, metrics, home)?
        .into_iter()
        .map(|component| {
            let call = moved_call(&component, position, columns).map_err(fail)?;
            let filter = component
                .filter
                .as_ref()
                .map(|filter| columns.moved(filter, position))
                .transpose()
                .map_err(fail)?;
            Ok(AggregateComponent {
                call,
                filter,
                ..component
            })
        })
        .collect()
}

/// The aggregate call of `component` over the columns of the relation at `position`.
fn moved_call(
    component: &AggregateComponent,
    position: usize,
    columns: &RelationColumns,
) -> Result<menura_model::expression::AggregateCall, InvariantViolation> {
    let expression = menura_model::expression::Expression::Aggregate {
        call: component.call.clone(),
        filter: None,
    };
    match columns.moved(&expression, position)? {
        menura_model::expression::Expression::Aggregate { call, .. } => Ok(call),
        _ => Err(InvariantViolation::ComponentMismatch),
    }
}

/// The dataset of the relation at `position` of `joins`.
pub(super) fn relation_dataset<'model>(
    joins: &BoundJoins,
    position: usize,
    model: &'model menura_model::internal_model::InternalModel,
) -> Result<&'model Dataset, PlanError> {
    let relation = joins.relations.get(position).ok_or_else(|| {
        PlanError::invariant(InvariantViolation::UnknownDataset, &slice::query_root())
    })?;
    model
        .dataset(&relation.dataset)
        .ok_or_else(|| at(InvariantViolation::UnknownDataset, &relation.origin))
}

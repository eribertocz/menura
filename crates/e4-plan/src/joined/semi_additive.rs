//! The semi-additive branches of a query with a join (SQJ-4.8, SQJ-5.8): a branch of a measured
//! instance whose components are those of one semi-additive metric, planned over the same
//! joined rows as the other branches.

use menura_model::expression::Expression;
use menura_model::internal_model::{Dataset, Metric, NormalizedName, SemiAdditive};
use menura_representations::bound_query::{BoundJoins, BoundQuery};
use menura_representations::logical_plan::{AggregateComponent, NamedExpression, PlanNode};
use menura_representations::origin::Origin;
use menura_representations::paths::{Branch, BranchKind, Branches};

use super::names::RelationColumns;
use crate::columns::{column_reference, read_fields};
use crate::error::PlanError;
use crate::metrics::{PlannedMetric, semi_additive_metric};
use crate::query_rows::RowSources;
use crate::semi_additive::{
    JoinedSemiAdditive, joined_semi_additive_plan, over_type, snapshot_fields,
};
use crate::slice;
use crate::snapshot_grain::{SnapshotAxis, check_snapshot_grains_among};

/// The semi-additive metric whose components `branch` holds, with its declaration, when
/// `branch` is the branch of a measured instance whose components are those of one
/// semi-additive metric (SQJ-4.8); `None` for its plain branch and for the key branch.
pub(super) fn semi_additive_of<'input>(
    branch: &Branch,
    metrics: &[PlannedMetric<'input>],
) -> Option<(&'input Metric, &'input SemiAdditive)> {
    match branch.kind {
        BranchKind::Relation { .. } => semi_additive_metric(branch, metrics).ok(),
        BranchKind::Keys | BranchKind::Plain | BranchKind::SemiAdditive { .. } => None,
    }
}

/// The plan columns the `Snapshot` of every semi-additive branch of `branches` reads: its
/// `over` and `entity` fields, read from its measured instance (SQJ-3.6).
///
/// # Errors
///
/// An internal error for a branch whose home dataset or columns the model does not have.
pub(super) fn snapshot_reads(
    branches: &Branches,
    metrics: &[PlannedMetric<'_>],
    columns: &RelationColumns,
    sources: &RowSources<'_>,
) -> Result<Vec<NormalizedName>, PlanError> {
    let mut read = Vec::new();
    for branch in branches.as_slice() {
        let (Some((_, declaration)), BranchKind::Relation { position }) =
            (semi_additive_of(branch, metrics), &branch.kind)
        else {
            continue;
        };
        let home = slice::home_dataset(branch, sources.model)?;
        let origin = Origin::Model(home.location.clone());
        for field in snapshot_fields(declaration) {
            let moved = column_reference(field.as_str())
                .and_then(|reference| columns.moved(&reference, *position))
                .map_err(|violation| PlanError::invariant(violation, &origin))?;
            read_fields(&moved, &mut read);
        }
    }
    Ok(read)
}

/// The rows of a semi-additive branch, deduplicated, and what its plan reads.
pub(super) struct SemiAdditiveRows<'input> {
    /// The joined rows deduplicated by the identity of the measured instance.
    pub(super) input: PlanNode,
    /// The position of the measured instance in `FROM`.
    pub(super) position: usize,
    /// Its dataset.
    pub(super) home: &'input Dataset,
    /// The `Aggregate` keys.
    pub(super) keys: &'input [NamedExpression],
    /// The components, over the columns of the measured instance.
    pub(super) components: &'input [AggregateComponent],
}

/// The plan of the semi-additive branch of `rows`, for `metric` and its `declaration`, up to
/// its `Aggregate` (SQJ-5.8).
///
/// # Errors
///
/// As [`joined_semi_additive_plan`].
pub(super) fn plan(
    rows: SemiAdditiveRows<'_>,
    (metric, declaration): (&Metric, &SemiAdditive),
    query: &BoundQuery,
    joins: &BoundJoins,
    columns: &RelationColumns,
    sources: &RowSources<'_>,
) -> Result<PlanNode, PlanError> {
    let position = rows.position;
    let moved = |expression: &Expression| columns.moved(expression, position);
    let through_instance = |dimension: usize| reads_through(joins, dimension, position);
    joined_semi_additive_plan(
        &JoinedSemiAdditive {
            input: rows.input,
            query,
            metric,
            declaration,
            home: rows.home,
            keys: rows.keys,
            components: rows.components,
            moved: &moved,
            through_instance: &through_instance,
        },
        sources,
    )
}

/// `E4-03` at the first dimension of `query`, in query order, that reads the time `over` of a
/// semi-additive branch of `branches` through its measured instance at a grain finer than its
/// `snapshot_grain` (SQJ-5.8, E4-7.8). A dimension that reads the same field through another
/// relation is an ordinary dimension.
///
/// # Errors
///
/// [`PlanError::SplitSnapshot`] for that dimension, and an internal error for a branch the
/// model cannot type.
pub(super) fn check_split_snapshots(
    query: &BoundQuery,
    joins: &BoundJoins,
    branches: &Branches,
    metrics: &[PlannedMetric<'_>],
    sources: &RowSources<'_>,
) -> Result<(), PlanError> {
    let mut placed_axes = Vec::new();
    for branch in branches.as_slice() {
        let (Some((metric, declaration)), BranchKind::Relation { position }) =
            (semi_additive_of(branch, metrics), &branch.kind)
        else {
            continue;
        };
        let Some(snapshot_grain) = declaration.snapshot_grain else {
            continue;
        };
        let home = slice::home_dataset(branch, sources.model)?;
        let over_type = over_type(declaration, home).map_err(|violation| {
            PlanError::invariant(violation, &Origin::Model(metric.location.clone()))
        })?;
        let axis = SnapshotAxis {
            over: &declaration.over,
            over_type,
            snapshot_grain,
        };
        placed_axes.push((axis, *position));
    }
    for dimension in 0..joins.dimensions.len() {
        let read: Vec<SnapshotAxis<'_>> = placed_axes
            .iter()
            .filter(|(_, position)| reads_through(joins, dimension, *position))
            .map(|(axis, _)| *axis)
            .collect();
        check_snapshot_grains_among(query, &read, |considered| considered == dimension)?;
    }
    Ok(())
}

/// Whether the query dimension at `dimension` reads its field through the relation at
/// `position` of `FROM`.
fn reads_through(joins: &BoundJoins, dimension: usize, position: usize) -> bool {
    joins
        .dimensions
        .get(dimension)
        .is_some_and(|joined| joined.relation == Some(position))
}

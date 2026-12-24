//! The plan of a semi-additive branch of a query with a join (SQJ-5.8): the deduplicated rows
//! of its measured instance, reduced by a `Snapshot` and recomposed across entities as in a
//! query without a join (E4-7.1). `over` and `entity` are read from the measured instance's
//! own row (SQJ-3.6), and its `Population` is never joined to the relations of `FROM`.

use menura_contracts::types::common::Grain;
use menura_model::expression::Expression;
use menura_model::internal_model::{Dataset, Metric, MissingHandling, SemiAdditive};
use menura_representations::bound_query::BoundQuery;
use menura_representations::logical_plan::{
    AggregateComponent, NamedExpression, PlanNode, SnapshotMissing, SnapshotOver, SnapshotRule,
    TimeSnapshot,
};
use menura_representations::names::ColumnName;
use menura_representations::origin::Origin;

use super::rule::{self, over_type, unit_key_among};
use super::time::periods_with_data;
use super::{recomposition, snapshot};
use crate::dimensions::grain_unit;
use crate::error::{InvariantViolation, PlanError};
use crate::population::{PopulationRequest, plan_population_shared};
use crate::query_rows::RowSources;
use crate::snapshot_grain::SnapshotAxis;

/// The column of the unit of periods that holds a period.
const PERIOD: &str = "period";

/// A semi-additive branch of a query with a join, over the rows of its measured instance.
pub(crate) struct JoinedSemiAdditive<'input> {
    /// The joined, filtered rows, deduplicated by the identity of the measured instance.
    pub(crate) input: PlanNode,
    /// The query.
    pub(crate) query: &'input BoundQuery,
    /// The semi-additive metric whose components the branch holds.
    pub(crate) metric: &'input Metric,
    /// Its declaration.
    pub(crate) declaration: &'input SemiAdditive,
    /// The dataset of the measured instance.
    pub(crate) home: &'input Dataset,
    /// The `Aggregate` keys of the branch.
    pub(crate) keys: &'input [NamedExpression],
    /// Its components, over the columns of the measured instance.
    pub(crate) components: &'input [AggregateComponent],
    /// Moves an expression over the `Scan` of `home` to the columns of the measured instance.
    pub(crate) moved: &'input dyn Fn(&Expression) -> Result<Expression, InvariantViolation>,
    /// Whether the query dimension at a position reads its field through the measured
    /// instance: only such a dimension is `over` for the evaluation unit (SQJ-5.8).
    pub(crate) through_instance: &'input dyn Fn(usize) -> bool,
}

/// The plan of `branch`, up to its `Aggregate`: the `Snapshot` of its rows, then the
/// recomposition of each component across entities, by the same keys (SQJ-5.8, E4-7.1).
///
/// # Errors
///
/// `ESEC-02` and `EQRY-03` from the row policies of the population (E4-6.9), and an internal
/// error for a declaration E2 never lets through a query with a join.
pub(crate) fn joined_semi_additive_plan(
    branch: &JoinedSemiAdditive<'_>,
    sources: &RowSources<'_>,
) -> Result<PlanNode, PlanError> {
    let origin = Origin::Model(branch.metric.location.clone());
    let fail = |violation| PlanError::invariant(violation, &origin);
    let declaration = branch.declaration;
    let entity = rule::entity_columns(declaration, branch.home)
        .and_then(|columns| {
            columns
                .into_iter()
                .map(|named| {
                    Ok(NamedExpression {
                        expression: (branch.moved)(&named.expression)?,
                        ..named
                    })
                })
                .collect()
        })
        .map_err(fail)?;
    let over = rule::over_column(declaration, branch.home)
        .and_then(|over| (branch.moved)(&over))
        .map_err(fail)?;
    let over = match declaration.snapshot_grain {
        Some(grain) => SnapshotOver::Time(time_snapshot(branch, over, grain, sources)?),
        None => SnapshotOver::Field(over),
    };
    let rule = SnapshotRule {
        metric: branch.metric.name.clone(),
        keys: branch.keys.to_vec(),
        entity,
        components: branch.components.to_vec(),
        aggregation: declaration.aggregation,
        nulls: declaration.nulls,
        over,
    };
    let snapshot = snapshot(branch.input.clone(), rule, &origin).map_err(fail)?;
    recomposition(snapshot, branch.keys, branch.components, &origin)
}

/// The time `over` of `branch`, whose `over` column is `over`, at `grain`, its
/// `snapshot_grain`: the periods with data of the rows that remain after the joins and `WHERE`
/// (E4-7.3), the expected entities of its population, read alone (ADD-4.4), and `missing:
/// exclude`, the only `missing` SQJ-3.6 admits. The SQL form has no `date_range` (SQJ-5.8).
fn time_snapshot(
    branch: &JoinedSemiAdditive<'_>,
    over: Expression,
    grain: Grain,
    sources: &RowSources<'_>,
) -> Result<TimeSnapshot, PlanError> {
    let origin = Origin::Model(branch.metric.location.clone());
    let fail = |violation| PlanError::invariant(violation, &origin);
    let declaration = branch.declaration;
    let (Some(population), Some(MissingHandling::Exclude), Some(unexpected)) = (
        &declaration.population,
        declaration.missing,
        declaration.unexpected,
    ) else {
        return Err(fail(InvariantViolation::UnknownPopulation));
    };
    let period = Expression::DateTrunc {
        unit: grain_unit(grain),
        operand: Box::new(over),
    };
    let over_type = over_type(declaration, branch.home).map_err(fail)?;
    let periods = periods_with_data(branch.input.clone(), period.clone(), &origin)?;
    let expected = plan_population_shared(
        PopulationRequest {
            home: &branch.home.name,
            population,
            grain,
            periods,
            period: ColumnName::new(PERIOD),
            has_reference_time: branch.query.time().reference_time.is_some(),
        },
        sources.security,
        sources.model,
        sources.index.policies(),
        sources.catalog,
        sources.shared,
    )?;
    let axis = SnapshotAxis {
        over: &declaration.over,
        over_type,
        snapshot_grain: grain,
    };
    Ok(TimeSnapshot {
        period,
        grain,
        unit: unit_key_among(branch.query, &axis, branch.through_instance),
        missing: SnapshotMissing::Exclude,
        expected: Box::new(expected),
        unexpected,
    })
}

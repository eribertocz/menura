//! The plan of a query with grouping sets (SQG-1.2, SQG-5.1): the query of each grouping set,
//! and the `Concatenate` of their plans, each ending with the `Project` of every output.
//!
//! The query Qi of a grouping set Si keeps the dimensions that are keys of Si and every metric,
//! without its grouping items, ordering and limit: E3, E4 and E5 plan it as the query it is.
//! [`grouping_sets_plan`] then projects the outputs of each plan in the order of the query,
//! every key absent from Si as NULL of its type and every grouping item as its value for Si,
//! concatenates them in the order of the sets, and sorts and limits the concatenated rows. The
//! nodes take no position of the query for granted beyond its output columns, so a wide-table
//! query with grouping sets can be planned with them too (SQG-9.9).

use menura_model::expression::{Expression, Literal};
use menura_representations::bound_query::{
    BoundJoins, BoundMetric, BoundMetricKind, BoundQuery, BoundQueryParts,
};
use menura_representations::columns::{Columns, OutputColumn};
use menura_representations::grouping::{GroupingItem, GroupingSet};
use menura_representations::logical_plan::{
    NamedExpression, Operation, OutputSchema, PlanNode, SchemaColumn,
};
use menura_representations::names::ColumnName;
use menura_representations::origin::{Origin, QueryLocation};

use crate::columns::column_reference;
use crate::error::{InvariantViolation, PlanError};
use crate::output::order_and_limit;
use crate::result_naming::plan_column_names;
use crate::typing::typed_column;

/// The query Qi of the grouping set `set` of `query` (SQG-1.2): its dimensions that are keys
/// of `set` and its metrics, in output order, without grouping items, ordering, limit,
/// rankings or grouping sets. Its other parts are those of `query`.
#[must_use]
pub fn grouping_set_query(query: &BoundQuery, set: &GroupingSet) -> BoundQuery {
    let columns = query
        .columns()
        .iter()
        .enumerate()
        .filter(|(position, column)| match column {
            OutputColumn::Dimension(_) => set.has_key(*position),
            OutputColumn::Metric(metric) => !is_grouping_item(metric),
        })
        .map(|(_, column)| column.clone())
        .collect();
    let parts = BoundQueryParts {
        joins: query
            .parts()
            .joins
            .as_ref()
            .map(|joins| set_joins(query, joins, set)),
        order: Vec::new(),
        limit: None,
        rankings: Vec::new(),
        grouping: None,
        ..query.parts().clone()
    };
    BoundQuery::new(
        Columns::in_select_order(columns),
        query.time().clone(),
        parts,
    )
}

/// The joins of `query` restricted to the outputs of the query of `set`: its dimensions that
/// are keys of `set` and its metrics that are not grouping items, in output order.
fn set_joins(query: &BoundQuery, joins: &BoundJoins, set: &GroupingSet) -> BoundJoins {
    let mut dimensions = joins.dimensions.iter();
    let mut metric_relations = joins.metric_relations.iter();
    let mut kept_dimensions = Vec::new();
    let mut kept_metric_relations = Vec::new();
    for (position, column) in query.columns().iter().enumerate() {
        match column {
            OutputColumn::Dimension(_) => {
                if let Some(dimension) = dimensions.next().filter(|_| set.has_key(position)) {
                    kept_dimensions.push(dimension.clone());
                }
            }
            OutputColumn::Metric(metric) => {
                if let Some(relations) = metric_relations
                    .next()
                    .filter(|_| !is_grouping_item(metric))
                {
                    kept_metric_relations.push(relations.clone());
                }
            }
        }
    }
    BoundJoins {
        dimensions: kept_dimensions,
        metric_relations: kept_metric_relations,
        ..joins.clone()
    }
}

/// One planned grouping set: the set and the plan of its query (E3 to E5).
#[derive(Debug, Clone, Copy)]
pub struct PlannedSet<'plan> {
    /// The grouping set.
    pub set: &'plan GroupingSet,
    /// The plan of its query [`grouping_set_query`], whose columns are the outputs of that
    /// query in order.
    pub plan: &'plan PlanNode,
}

/// The plan of `query` from the plans of its grouping sets, in their order (SQG-5.1): each
/// plan under a `Project` of the outputs of `query`, one `Concatenate` of them when there are
/// two or more, then `Sort` and `Limit` (E4-9).
///
/// # Errors
///
/// An internal error when a plan does not output the columns of its query, when a key is a
/// key of no set, or when a grouping item does not type.
pub fn grouping_sets_plan(
    query: &BoundQuery,
    planned: &[PlannedSet<'_>],
) -> Result<PlanNode, PlanError> {
    let origin = Origin::Query(query_origin(query));
    let key_types = key_types(query, planned, &origin)?;
    let mut projects = planned
        .iter()
        .map(|planned| set_project(query, *planned, &key_types, &origin))
        .collect::<Result<Vec<_>, _>>()?;
    let node = if projects.len() == 1 {
        projects.pop().ok_or_else(|| invariant(&origin))?
    } else {
        concatenate(projects, origin)?
    };
    order_and_limit(query, node)
}

/// Where the first output of `query` is written: the origin of the nodes that combine the
/// grouping sets.
fn query_origin(query: &BoundQuery) -> QueryLocation {
    query.columns().first().map_or_else(
        || QueryLocation::new("/sql", None),
        |column| match column {
            OutputColumn::Dimension(dimension) => dimension.origin.clone(),
            OutputColumn::Metric(metric) => metric.origin.clone(),
        },
    )
}

/// The `Concatenate` of `projects`, whose columns have the same names and types: each column
/// nullable when it is nullable in one input (SQG-6.1).
///
/// # Errors
///
/// An internal error when there are fewer than two `projects`, or their columns differ (E4-3).
fn concatenate(projects: Vec<PlanNode>, origin: Origin) -> Result<PlanNode, PlanError> {
    let mut columns: Vec<SchemaColumn> = projects
        .first()
        .map(|first| first.schema().columns().to_vec())
        .unwrap_or_default();
    for project in projects.iter().skip(1) {
        for (column, other) in columns.iter_mut().zip(project.schema().columns()) {
            column.nullable |= other.nullable;
        }
    }
    PlanNode::new(
        Operation::Concatenate { inputs: projects },
        OutputSchema::new(columns),
        origin,
    )
    .map_err(PlanError::from)
}

/// The column of each output of `query` in the plan of a set it is a key of, for each
/// dimension output; `None` for a metric.
fn key_types(
    query: &BoundQuery,
    planned: &[PlannedSet<'_>],
    origin: &Origin,
) -> Result<Vec<Option<SchemaColumn>>, PlanError> {
    query
        .columns()
        .iter()
        .enumerate()
        .map(|(position, column)| match column {
            OutputColumn::Metric(_) => Ok(None),
            OutputColumn::Dimension(_) => planned
                .iter()
                .find_map(|planned| {
                    let index = set_index(query, planned.set, position)?;
                    planned.plan.schema().columns().get(index).cloned()
                })
                .map(Some)
                .ok_or_else(|| invariant(origin)),
        })
        .collect()
}

/// The `Project` of the outputs of `query` over the plan of one grouping set (SQG-1.2).
fn set_project(
    query: &BoundQuery,
    planned: PlannedSet<'_>,
    key_types: &[Option<SchemaColumn>],
    origin: &Origin,
) -> Result<PlanNode, PlanError> {
    let names = plan_column_names(query);
    let input = planned.plan;
    let mut expressions = Vec::new();
    let mut columns = Vec::new();
    for (position, (column, name)) in query.columns().iter().zip(names).enumerate() {
        let (expression, schema_column) = match column {
            OutputColumn::Metric(BoundMetric {
                kind: BoundMetricKind::Grouping(item),
                ..
            }) => grouping_output(item, planned.set, name.clone(), input, origin)?,
            _ => match set_index(query, planned.set, position) {
                Some(index) => read_output(input, index, name.clone(), origin)?,
                None => absent_key(key_types.get(position), name.clone(), origin)?,
            },
        };
        expressions.push(NamedExpression {
            name,
            expression,
            derived: None,
        });
        columns.push(schema_column);
    }
    PlanNode::new(
        Operation::Project {
            input: Box::new(input.clone()),
            expressions,
        },
        OutputSchema::new(columns),
        origin.clone(),
    )
    .map_err(PlanError::from)
}

/// The column `name` that reads the output at `index` of `input`, with its type.
fn read_output(
    input: &PlanNode,
    index: usize,
    name: ColumnName,
    origin: &Origin,
) -> Result<(Expression, SchemaColumn), PlanError> {
    let read = input
        .schema()
        .columns()
        .get(index)
        .ok_or_else(|| invariant(origin))?;
    let expression = column_reference(read.name.as_str())
        .map_err(|violation| PlanError::invariant(violation, origin))?;
    Ok((
        expression,
        SchemaColumn {
            name,
            ..read.clone()
        },
    ))
}

/// The column `name` of a key absent from the set: NULL of the type of the key (SQG-1.2).
fn absent_key(
    key: Option<&Option<SchemaColumn>>,
    name: ColumnName,
    origin: &Origin,
) -> Result<(Expression, SchemaColumn), PlanError> {
    let key = key
        .and_then(Option::as_ref)
        .ok_or_else(|| invariant(origin))?;
    Ok((
        Expression::Literal(Literal::Null),
        SchemaColumn {
            name,
            logical_type: key.logical_type.clone(),
            nullable: true,
        },
    ))
}

/// The column `name` of a grouping item in a row of `set`: its value, of the type of its
/// expression, never NULL when it is one `GROUPING (…)` term (SQG-3.2, SQG-6.1).
fn grouping_output(
    item: &GroupingItem,
    set: &GroupingSet,
    name: ColumnName,
    input: &PlanNode,
    origin: &Origin,
) -> Result<(Expression, SchemaColumn), PlanError> {
    let expression = item.value(set);
    let mut column = typed_column(name, &expression, input.schema())
        .map_err(|violation| PlanError::invariant(violation, origin))?;
    if item.is_lone_term() {
        column.nullable = false;
    }
    Ok((expression, column))
}

/// The position, among the columns of the query of `set`, of the output at `position` of
/// `query`; `None` when that query does not have it: a key absent from `set`, or a grouping
/// item.
fn set_index(query: &BoundQuery, set: &GroupingSet, position: usize) -> Option<usize> {
    let kept = |(index, column): (usize, &OutputColumn<_, BoundMetric>)| match column {
        OutputColumn::Dimension(_) => set.has_key(index),
        OutputColumn::Metric(metric) => !is_grouping_item(metric),
    };
    let columns: Vec<_> = query.columns().iter().enumerate().collect();
    let column = columns.get(position).copied()?;
    if !kept(column) {
        return None;
    }
    Some(
        columns
            .iter()
            .take(position)
            .filter(|column| kept(**column))
            .count(),
    )
}

/// Whether `metric` is a grouping item (SQG-3.2).
fn is_grouping_item(metric: &BoundMetric) -> bool {
    matches!(metric.kind, BoundMetricKind::Grouping(_))
}

/// The internal error of plans that do not match their grouping sets.
fn invariant(origin: &Origin) -> PlanError {
    PlanError::invariant(InvariantViolation::UntypedExpression, origin)
}

//! Rows 4 to 9 of E2-5. Each row is checked over every element before the next row, and the
//! first element in query order that fails is reported, located at that element (E2-5.3).

use std::collections::BTreeSet;

use menura_model::expression::Expression;
use menura_model::internal_model::NormalizedName;
use menura_representations::names::OutputName;
use menura_representations::origin::QueryLocation;
use menura_representations::query_tree::{JoinSides, QueryRanking, join_order};

use crate::authorized_query::ResolvedName;
use crate::elements::{
    ColumnRole, ResolvedColumn, ResolvedElements, ResolvedFilter, ResolvedJoin, reference_of,
};
use crate::error::{BindCode, BindDiagnostic};
use crate::names::{output_key, written_expression_reference};
use crate::walk::nodes;

/// Rows 4 to 9, in order, over the elements row 3 resolved, in a block that is unaggregated
/// when `unaggregated` (SQN-1.3), and the `rankings` entries, whose rank outputs follow the
/// output columns (RNK-3.4, RNK-3.5).
pub(crate) fn check_rows_4_to_9(
    elements: &ResolvedElements<'_>,
    unaggregated: bool,
    rankings: &[QueryRanking],
) -> Result<(), BindDiagnostic> {
    let sql_form = elements.relation.is_some();
    metric_in_conditions(&elements.joins)?;
    metric_in_dimensions(&elements.columns, sql_form, unaggregated)?;
    field_in_metrics(&elements.columns, sql_form)?;
    aggregate_in_where(&elements.filters)?;
    window_in_where(&elements.filters)?;
    if !sql_form {
        cross_dataset_filter(&elements.filters)?;
    }
    name_collision(&elements.columns, rankings, sql_form)
}

/// Row 4 for the `ON` conditions, which come before the columns in query order (SQJ-3.5): a
/// name that resolves to a metric is `E_METRIC_IN_DIMENSIONS`, because a join never reads a
/// measure (SQJ-3.3).
fn metric_in_conditions(joins: &[ResolvedJoin<'_>]) -> Result<(), BindDiagnostic> {
    let sides: Vec<JoinSides> = joins.iter().map(|join| join.join.sides.clone()).collect();
    for join in join_order(&sides)
        .into_iter()
        .filter_map(|index| joins.get(index))
    {
        let Some(condition) = &join.condition else {
            continue;
        };
        let references = nodes(&condition.expression)
            .into_iter()
            .filter_map(reference_of);
        for (reference, target) in references.zip(&join.targets) {
            if matches!(target, ResolvedName::Metric(_)) {
                return Err(BindDiagnostic::new(
                    BindCode::MetricInDimensions,
                    format!(
                        "`{}` names a metric, which an `ON` condition never reads; a join \
                         reads fields only",
                        written_expression_reference(reference)
                    ),
                    &condition.origin,
                ));
            }
        }
    }
    Ok(())
}

/// The datasets whose fields `filter` reads, ordered by name without repeats.
pub(crate) fn filter_datasets(filter: &ResolvedFilter<'_>) -> Vec<NormalizedName> {
    let datasets: BTreeSet<&NormalizedName> = filter
        .targets
        .iter()
        .filter_map(|target| match target {
            ResolvedName::Field(field) => Some(&field.dataset),
            ResolvedName::Metric(_) => None,
        })
        .collect();
    datasets.into_iter().cloned().collect()
}

/// Row 4: a dimension MUST name a field, and an expression dimension of the SQL form MUST read
/// fields and no metric (E2-3.3, E1-4.9); a value item of an unaggregated block may read no field
/// (SQN-4.4).
fn metric_in_dimensions(
    columns: &[ResolvedColumn<'_>],
    sql_form: bool,
    unaggregated: bool,
) -> Result<(), BindDiagnostic> {
    for column in columns
        .iter()
        .filter(|column| column.role == ColumnRole::Dimension)
    {
        let metric = column
            .reads
            .iter()
            .find(|read| matches!(read.target, ResolvedName::Metric(_)));
        let message = match metric {
            Some(read) if sql_form => format!(
                "`{}` names a metric, which a `SELECT` item reads only inside `AGG(…)`; \
                 write `AGG({})`",
                read.written, read.written
            ),
            Some(read) => format!(
                "dimension `{}` names a metric; request it under `metrics`",
                read.written
            ),
            None if column.reads.is_empty() && !unaggregated => format!(
                "`{}` reads no field; a `SELECT` item without `AGG(…)` reads fields of the \
                 relation",
                column.output_name.as_str()
            ),
            None => continue,
        };
        return Err(BindDiagnostic::new(
            BindCode::MetricInDimensions,
            message,
            column.origin,
        ));
    }
    Ok(())
}

/// Row 5: a metric MUST name a metric, and `AGG(…)` of the SQL form MUST take a metric
/// (E2-3.3, E1-4.9).
fn field_in_metrics(columns: &[ResolvedColumn<'_>], sql_form: bool) -> Result<(), BindDiagnostic> {
    for column in columns
        .iter()
        .filter(|column| column.role == ColumnRole::Metric)
    {
        let field = column
            .reads
            .iter()
            .find(|read| matches!(read.target, ResolvedName::Field(_)));
        if let Some(read) = field {
            let message = if sql_form {
                format!(
                    "`AGG({})` names a field; `AGG(…)` takes a metric of the relation, and a \
                     field is a `SELECT` item of its own",
                    read.written
                )
            } else {
                format!(
                    "metric `{}` names a field; request it under `dimensions`, or name a metric",
                    read.written
                )
            };
            return Err(BindDiagnostic::new(
                BindCode::FieldInMetrics,
                message,
                column.origin,
            ));
        }
    }
    Ok(())
}

/// Row 6: a filter holds no aggregate and no metric, inside its windowed calls included.
fn aggregate_in_where(filters: &[ResolvedFilter<'_>]) -> Result<(), BindDiagnostic> {
    let found = filters.iter().find(|filter| {
        let aggregates = nodes(&filter.filter.expression).into_iter().any(|node| {
            matches!(
                node,
                Expression::Aggregate { .. } | Expression::MetricAggregate(_)
            )
        });
        aggregates
            || filter
                .targets
                .iter()
                .any(|target| matches!(target, ResolvedName::Metric(_)))
    });
    match found {
        Some(filter) => Err(BindDiagnostic::new(
            BindCode::AggregateInWhere,
            "this filter holds an aggregate or a metric; a filter reads fields only".to_owned(),
            &filter.filter.origin,
        )),
        None => Ok(()),
    }
}

/// Row 7: a filter holds no windowed call (E1-3.2, E0F-2.4).
fn window_in_where(filters: &[ResolvedFilter<'_>]) -> Result<(), BindDiagnostic> {
    let found = filters
        .iter()
        .find_map(|filter| Some((filter, filter.filter.windowed_calls.first()?)));
    match found {
        Some((filter, call)) => Err(BindDiagnostic::new(
            BindCode::WindowInWhere,
            format!(
                "this filter has a window function, `{}`; a filter is a condition on each row",
                call.text
            ),
            &filter.filter.origin,
        )),
        None => Ok(()),
    }
}

/// Row 8: a filter reads fields of one dataset at most.
fn cross_dataset_filter(filters: &[ResolvedFilter<'_>]) -> Result<(), BindDiagnostic> {
    match filters
        .iter()
        .find(|filter| filter_datasets(filter).len() > 1)
    {
        Some(filter) => Err(BindDiagnostic::new(
            BindCode::CrossDatasetFilter,
            "this filter reads fields of more than one dataset; write one filter per dataset"
                .to_owned(),
            &filter.filter.origin,
        )),
        None => Ok(()),
    }
}

/// Row 9: in the SQL form, output names are distinct after the upper-case mapping (E2-5.5);
/// in either form, a rank output, which follows the columns, has the name of no other output
/// (RNK-3.4). In the wide-table form two columns may have equal names (QRY-8.1), but the
/// grouping output of `grouping_sets`, which follows the metrics, has the name of no other
/// output (SQG-9.3). The first output whose name equals the name of an earlier output it may
/// not share is reported, a rank output at its entry's `output` (RNK-8.1.1) and the grouping
/// output at the extension's `output`.
fn name_collision(
    columns: &[ResolvedColumn<'_>],
    rankings: &[QueryRanking],
    sql_form: bool,
) -> Result<(), BindDiagnostic> {
    let mut seen = BTreeSet::new();
    for column in columns {
        let distinct = sql_form || column.grouping.is_some();
        if !seen.insert(output_key(column.output_name)) && distinct {
            return Err(collision(column.output_name, column.origin));
        }
    }
    for ranking in rankings {
        if !seen.insert(output_key(&ranking.output)) {
            return Err(collision(&ranking.output, &ranking.output_origin));
        }
    }
    Ok(())
}

/// `E_NAME_COLLISION` for the output `name`, written at `origin`.
fn collision(name: &OutputName, origin: &QueryLocation) -> BindDiagnostic {
    BindDiagnostic::new(
        BindCode::NameCollision,
        format!(
            "output name `{}` is already the name of an earlier column, ignoring case; give one \
             of them another alias",
            name.as_str()
        ),
        origin,
    )
}

//! The checks of the wide-table extension `grouping_sets` at row 12b (SQG-9.4), in their order:
//! `EQRY-10` for a name that matches no dimension output (SQG-9.2), `EQRY-05` for a name a set
//! lists twice, then `EQRY-05` for more than 64 sets, for more than 31 dimension outputs, and
//! for `rankings` with `grouping_sets`. Each check runs over every set before the next one.

use menura_representations::bound_query::{
    BoundDimension, BoundMetric, BoundMetricKind, BoundOrderItem,
};
use menura_representations::columns::{Columns, OutputColumn};
use menura_representations::grouping::{
    GroupingSet, GroupingSets, MAXIMUM_GROUPING_ARGUMENTS, MAXIMUM_GROUPING_SETS,
};
use menura_representations::query_tree::{
    QueryGroupingSets, QueryLimit, QueryRanking, QuerySetName,
};

use super::order::{output_position, unmatched_output};
use crate::error::{BindCode, BindDiagnostic};

/// The grouping sets of `extension`, each name resolved to the dimension output it matches
/// among `keys`, the keys of every output name (SQG-9.2); `None` without the extension.
///
/// # Errors
///
/// The first failing check of SQG-9.4, in its order.
pub(crate) fn resolve_grouping_sets(
    columns: &Columns<BoundDimension, BoundMetric>,
    keys: &[String],
    extension: Option<&QueryGroupingSets>,
    rankings: &[QueryRanking],
) -> Result<Option<GroupingSets>, BindDiagnostic> {
    let Some(extension) = extension else {
        return Ok(None);
    };
    let positions = extension
        .sets
        .iter()
        .map(|set| {
            set.iter()
                .map(|name| dimension_position(columns, keys, name))
                .collect::<Result<Vec<_>, _>>()
        })
        .collect::<Result<Vec<_>, _>>()?;
    for (set, positions) in extension.sets.iter().zip(&positions) {
        check_repeated_names(set, positions)?;
    }
    check_bounds(columns, extension, rankings)?;
    let sets = extension
        .sets
        .iter()
        .zip(positions)
        .map(|(set, positions)| GroupingSet::new(positions, written(set)))
        .collect();
    Ok(GroupingSets::of_extension(sets, extension.origin.clone()))
}

/// `EQRY-10`: the position of the one dimension output that `name` matches (SQG-9.2).
fn dimension_position(
    columns: &Columns<BoundDimension, BoundMetric>,
    keys: &[String],
    name: &QuerySetName,
) -> Result<usize, BindDiagnostic> {
    let fix = "list dimensions of the query in a grouping set";
    let Some(position) = output_position(keys, &name.output) else {
        return Err(unmatched_output(keys, &name.output, &name.origin, fix));
    };
    match columns.get(position) {
        Some(OutputColumn::Dimension(_)) => Ok(position),
        _ => Err(BindDiagnostic::new(
            BindCode::UnknownOrderOutput,
            format!(
                "`{}` is not a dimension output of the query; {fix}",
                name.output.as_str()
            ),
            &name.origin,
        )),
    }
}

/// `EQRY-05`: a name that `set` lists twice, located at its second occurrence (SQG-9.4).
fn check_repeated_names(set: &[QuerySetName], positions: &[usize]) -> Result<(), BindDiagnostic> {
    for (index, (name, position)) in set.iter().zip(positions).enumerate() {
        if positions
            .iter()
            .take(index)
            .any(|earlier| earlier == position)
        {
            return Err(invalid(
                format!(
                    "`{}` is listed twice in one grouping set; list each dimension once",
                    name.output.as_str()
                ),
                name,
            ));
        }
    }
    Ok(())
}

/// `EQRY-05`: more than 64 sets, more than 31 dimension outputs, or `rankings` (SQG-9.4).
fn check_bounds(
    columns: &Columns<BoundDimension, BoundMetric>,
    extension: &QueryGroupingSets,
    rankings: &[QueryRanking],
) -> Result<(), BindDiagnostic> {
    let count = extension.sets.len();
    if count > MAXIMUM_GROUPING_SETS {
        return Err(BindDiagnostic::new(
            BindCode::InvalidGroupingSets,
            format!(
                "`grouping_sets` has {count} sets; a query has at most \
                 {MAXIMUM_GROUPING_SETS} grouping sets"
            ),
            &extension.sets_origin,
        ));
    }
    let dimensions = columns.dimensions().count();
    if dimensions > MAXIMUM_GROUPING_ARGUMENTS {
        return Err(BindDiagnostic::new(
            BindCode::InvalidGroupingSets,
            format!(
                "the query has {dimensions} dimensions; a query with `grouping_sets` has at \
                 most {MAXIMUM_GROUPING_ARGUMENTS}, one bit each in the grouping output"
            ),
            &extension.origin,
        ));
    }
    if !rankings.is_empty() {
        return Err(BindDiagnostic::new(
            BindCode::InvalidGroupingSets,
            "a query with `grouping_sets` has no `rankings`; send them as two queries".to_owned(),
            &extension.origin,
        ));
    }
    Ok(())
}

/// The set as written, by its output names: `(region, year)`, or `()` for the grand total.
fn written(set: &[QuerySetName]) -> String {
    let names: Vec<&str> = set.iter().map(|name| name.output.as_str()).collect();
    format!("({})", names.join(", "))
}

/// `EQRY-05` with `message`, located at `name`.
fn invalid(message: String, name: &QuerySetName) -> BindDiagnostic {
    BindDiagnostic::new(BindCode::InvalidGroupingSets, message, &name.origin)
}

/// `EQRY-04`: with `grouping_sets`, a limit needs an ordering that also includes the grouping
/// output, because a subtotal row and a NULL group can otherwise tie on every dimension output
/// (SQG-9.8). [`check_limit`](super::order::check_limit) checks the dimension outputs first.
pub(crate) fn check_grouping_output_limit(
    columns: &Columns<BoundDimension, BoundMetric>,
    order: &[BoundOrderItem],
    limit: Option<&QueryLimit>,
    grouping: Option<&GroupingSets>,
) -> Result<(), BindDiagnostic> {
    let (Some(limit), Some(_)) = (limit, grouping.and_then(GroupingSets::extension_origin)) else {
        return Ok(());
    };
    let grouping_output = columns.iter().enumerate().find_map(|(position, column)| {
        matches!(
            column,
            OutputColumn::Metric(BoundMetric {
                kind: BoundMetricKind::Grouping(_),
                ..
            })
        )
        .then_some((position, column))
    });
    let Some((position, OutputColumn::Metric(output))) = grouping_output else {
        return Ok(());
    };
    if order.iter().any(|item| item.column == position) {
        return Ok(());
    }
    Err(BindDiagnostic::new(
        BindCode::LimitWithoutTotalOrder,
        format!(
            "a `limit` needs an `order_by` that includes the grouping output `{}`, because a \
             subtotal row and a NULL group can tie on every dimension",
            output.output_name.as_str()
        ),
        &limit.origin,
    ))
}

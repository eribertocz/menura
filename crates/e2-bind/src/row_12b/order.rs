//! `EQRY-10` (QRY-4.5, QRY-8.2, E2-5.5) and `EQRY-04` (QRY-4.6): the ordering terms and the
//! limit.

use std::collections::BTreeSet;

use menura_representations::bound_query::{
    BoundDimension, BoundMetric, BoundMetricKind, BoundOrderItem,
};
use menura_representations::columns::{Columns, OutputColumn};
use menura_representations::grouping::GroupingSets;
use menura_representations::names::OutputName;
use menura_representations::origin::QueryLocation;
use menura_representations::query_tree::{QueryLimit, QueryOrderItem, QueryRanking};

use crate::error::{BindCode, BindDiagnostic};
use crate::names::output_key;

/// The keys of every output name of the query, in output order: the output columns, then the
/// rank outputs of `rankings` (RNK-3.4, RNK-3.5), each after the upper-case mapping (E2-5.5).
pub(crate) fn output_keys(
    columns: &Columns<BoundDimension, BoundMetric>,
    rankings: &[QueryRanking],
) -> Vec<String> {
    columns
        .iter()
        .map(|column| output_key(output_name(column)))
        .chain(rankings.iter().map(|ranking| output_key(&ranking.output)))
        .collect()
}

/// The position of the one output whose key, among `keys`, is the key of `name` (E2-5.5);
/// `None` when no output, or two or more, have that key (QRY-8.2).
pub(crate) fn output_position(keys: &[String], name: &OutputName) -> Option<usize> {
    let key = output_key(name);
    let mut matching = keys
        .iter()
        .enumerate()
        .filter(|(_, candidate)| **candidate == key)
        .map(|(position, _)| position);
    match (matching.next(), matching.next()) {
        (Some(position), None) => Some(position),
        _ => None,
    }
}

/// `EQRY-10`: each ordering term resolved to the one output whose name it matches after the
/// upper-case mapping (E2-5.5), a rank output included (QRY-4.5); the first term that matches
/// none, or two or more (QRY-8.2), is reported. `keys` are those of [`output_keys`].
pub(crate) fn bind_order(
    keys: &[String],
    order: &[QueryOrderItem],
) -> Result<Vec<BoundOrderItem>, BindDiagnostic> {
    order
        .iter()
        .map(|item| {
            let position = output_position(keys, &item.output);
            match position {
                Some(column) => Ok(bound_item(column, item)),
                None => Err(unmatched_output(
                    keys,
                    &item.output,
                    &item.origin,
                    "order by a dimension or a metric of the query",
                )),
            }
        })
        .collect()
}

/// `item` resolved to the output at position `column`.
pub(crate) fn bound_item(column: usize, item: &QueryOrderItem) -> BoundOrderItem {
    BoundOrderItem {
        column,
        direction: item.direction,
        nulls: item.nulls,
        origin: item.origin.clone(),
    }
}

/// `EQRY-10` for `name`, written at `origin`, which names no output of the query, or the name
/// of two or more outputs among `keys` (QRY-8.2); `fix` says what to name instead.
pub(crate) fn unmatched_output(
    keys: &[String],
    name: &OutputName,
    origin: &QueryLocation,
    fix: &str,
) -> BindDiagnostic {
    let key = output_key(name);
    let message = if keys.contains(&key) {
        format!(
            "`{}` is the name of two or more outputs of the query, ignoring case; give them \
             distinct aliases and {fix}",
            name.as_str()
        )
    } else {
        format!(
            "`{}` is not an output name of the query; {fix}",
            name.as_str()
        )
    };
    BindDiagnostic::new(BindCode::UnknownOrderOutput, message, origin)
}

/// `EQRY-04`: a limit needs an ordering that includes every dimension output.
pub(crate) fn check_limit(
    columns: &Columns<BoundDimension, BoundMetric>,
    order: &[BoundOrderItem],
    limit: Option<&QueryLimit>,
) -> Result<(), BindDiagnostic> {
    let Some(limit) = limit else {
        return Ok(());
    };
    let ordered: BTreeSet<usize> = order.iter().map(|item| item.column).collect();
    let total = columns.iter().enumerate().all(|(position, column)| {
        matches!(column, OutputColumn::Metric(_)) || ordered.contains(&position)
    });
    if total {
        return Ok(());
    }
    Err(BindDiagnostic::new(
        BindCode::LimitWithoutTotalOrder,
        "a `limit` needs an `order_by` that includes every dimension of the query".to_owned(),
        &limit.origin,
    ))
}

/// `EQRY-04`: with grouping sets, a limit needs an ordering that also includes, for each key
/// absent from at least one grouping set, a grouping item that is exactly `GROUPING (k)` for
/// that key (SQG-3.5).
pub(crate) fn check_grouping_limit(
    columns: &Columns<BoundDimension, BoundMetric>,
    order: &[BoundOrderItem],
    limit: Option<&QueryLimit>,
    grouping: Option<&GroupingSets>,
) -> Result<(), BindDiagnostic> {
    let (Some(limit), Some(grouping)) = (limit, grouping) else {
        return Ok(());
    };
    let ordered_terms: Vec<&[usize]> = order
        .iter()
        .filter_map(|item| match columns.get(item.column) {
            Some(OutputColumn::Metric(BoundMetric {
                kind: BoundMetricKind::Grouping(item),
                ..
            })) if item.is_lone_term() => item.calls().first().map(Vec::as_slice),
            _ => None,
        })
        .collect();
    let missing = columns.iter().enumerate().find(|(position, column)| {
        matches!(column, OutputColumn::Dimension(_))
            && grouping.is_sometimes_absent(*position)
            && !ordered_terms.contains(&std::slice::from_ref(position))
    });
    let Some((_, OutputColumn::Dimension(dimension))) = missing else {
        return Ok(());
    };
    Err(BindDiagnostic::new(
        BindCode::LimitWithoutTotalOrder,
        format!(
            "a `limit` needs an `order_by` that includes `GROUPING ({})`, as an item of its own, \
             because `{}` is a subtotal in some rows",
            dimension.output_name.as_str(),
            dimension.output_name.as_str()
        ),
        &limit.origin,
    ))
}

fn output_name(column: &OutputColumn<BoundDimension, BoundMetric>) -> &OutputName {
    match column {
        OutputColumn::Dimension(dimension) => &dimension.output_name,
        OutputColumn::Metric(metric) => &metric.output_name,
    }
}

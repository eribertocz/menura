//! The `rankings` entries (RNK-3): `EQRY-10` for a name that matches no output (RNK-3.1), and
//! `EQRY-14` for a partition by a metric or rank output (RNK-3.2) or an order by a rank output
//! (RNK-3.3), in query order: the entries in index order, and within an entry its
//! `partition_by` items, then its `order_by` items (RNK-8.1.2).

use std::collections::BTreeSet;

use menura_representations::bound_query::{
    BoundDimension, BoundMetric, BoundOrderItem, BoundRanking,
};
use menura_representations::columns::{Columns, OutputColumn};
use menura_representations::names::OutputName;
use menura_representations::origin::QueryLocation;
use menura_representations::query_tree::QueryRanking;

use super::order::{bound_item, output_position, unmatched_output};
use crate::error::{BindCode, BindDiagnostic};

/// A `rankings` entry whose names are resolved to output positions, every item kept.
pub(crate) struct ResolvedRanking<'tree> {
    entry: &'tree QueryRanking,
    partition_by: Vec<usize>,
    order: Vec<BoundOrderItem>,
}

/// `EQRY-10`: every `partition_by` item and `order_by` output of `rankings` resolved to the
/// one output whose name it matches among `keys` (E2-5.5, RNK-3.1), a rank output included;
/// the first in query order that matches none, or two or more (QRY-8.2), is reported, located
/// at that item (RNK-8.1.1).
pub(crate) fn resolve_rankings<'tree>(
    keys: &[String],
    rankings: &'tree [QueryRanking],
) -> Result<Vec<ResolvedRanking<'tree>>, BindDiagnostic> {
    rankings
        .iter()
        .map(|entry| {
            let partition_by = entry
                .partition_by
                .iter()
                .map(|item| {
                    output_position(keys, &item.output).ok_or_else(|| {
                        unmatched_output(
                            keys,
                            &item.output,
                            &item.origin,
                            "partition by a dimension of the query",
                        )
                    })
                })
                .collect::<Result<_, _>>()?;
            let order = entry
                .order
                .iter()
                .map(|item| {
                    output_position(keys, &item.output)
                        .map(|position| bound_item(position, item))
                        .ok_or_else(|| {
                            unmatched_output(
                                keys,
                                &item.output,
                                &item.origin,
                                "rank by a dimension or a metric of the query",
                            )
                        })
                })
                .collect::<Result<_, _>>()?;
            Ok(ResolvedRanking {
                entry,
                partition_by,
                order,
            })
        })
        .collect()
}

/// `EQRY-14`: a `partition_by` item names a dimension output (RNK-3.2), and an `order_by`
/// item names no rank output (RNK-3.3); the first item in query order that does not is
/// reported, located at that item (RNK-8.1.1).
pub(crate) fn check_rank_references(
    columns: &Columns<BoundDimension, BoundMetric>,
    rankings: &[ResolvedRanking<'_>],
) -> Result<(), BindDiagnostic> {
    for ranking in rankings {
        let partitions = ranking.entry.partition_by.iter().zip(&ranking.partition_by);
        for (item, position) in partitions {
            if !matches!(columns.get(*position), Some(OutputColumn::Dimension(_))) {
                return Err(invalid_reference(
                    &item.output,
                    &item.origin,
                    "is not a dimension output; partition by dimensions of the query",
                ));
            }
        }
        let orders = ranking.entry.order.iter().zip(&ranking.order);
        for (item, bound) in orders {
            if columns.get(bound.column).is_none() {
                return Err(invalid_reference(
                    &item.output,
                    &item.origin,
                    "is a rank output; rank by dimensions or metrics of the query",
                ));
            }
        }
    }
    Ok(())
}

/// The bound entries of `rankings`, which passed [`check_rank_references`]: a `partition_by`
/// output named twice partitions as if named once (RNK-2.2), and an `order_by` output named
/// again after its first item changes no rank (RNK-2.3), so neither is kept.
pub(crate) fn bound_rankings(rankings: Vec<ResolvedRanking<'_>>) -> Vec<BoundRanking> {
    rankings
        .into_iter()
        .map(|ranking| {
            let mut partitioned = BTreeSet::new();
            let partition_by = ranking
                .partition_by
                .into_iter()
                .filter(|position| partitioned.insert(*position))
                .collect();
            let mut ordered = BTreeSet::new();
            let order = ranking
                .order
                .into_iter()
                .filter(|item| ordered.insert(item.column))
                .collect();
            BoundRanking {
                output_name: ranking.entry.output.clone(),
                partition_by,
                order,
                method: ranking.entry.method,
                keep: ranking.entry.keep,
                origin: ranking.entry.origin.clone(),
            }
        })
        .collect()
}

/// `EQRY-14` for `name`, written at `origin`, with the reason `reason`.
fn invalid_reference(name: &OutputName, origin: &QueryLocation, reason: &str) -> BindDiagnostic {
    BindDiagnostic::new(
        BindCode::InvalidRankReference,
        format!("`{}` {reason}", name.as_str()),
        origin,
    )
}

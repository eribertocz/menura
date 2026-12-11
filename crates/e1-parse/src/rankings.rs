//! The `rankings` entries of the wide-table form, as written (RNK-2), each with its origin.

use menura_contracts::types::query::{OrderItem, RankingEntry};
use menura_representations::names::OutputName;
use menura_representations::origin::QueryLocation;
use menura_representations::query_tree::{QueryOrderItem, QueryPartitionItem, QueryRanking};

use crate::pointer;

/// The `rankings` entries of the extension data at index 0, in the order written. Every rank
/// output, `partition_by` item and `order_by` output is read as an alias (RNK-2.1, E1-5.1); E2
/// matches them to the output names (RNK-3).
pub(crate) fn rankings(entries: &[RankingEntry]) -> Vec<QueryRanking> {
    let array = pointer::extension_member(0, "rankings");
    entries
        .iter()
        .enumerate()
        .map(|(index, entry)| ranking(&pointer::item(&array, index), entry))
        .collect()
}

fn ranking(origin: &str, entry: &RankingEntry) -> QueryRanking {
    let partitions = format!("{origin}/partition_by");
    let orders = format!("{origin}/order_by");
    QueryRanking {
        output: OutputName::new(&entry.output),
        output_origin: at(&format!("{origin}/output")),
        partition_by: entry
            .partition_by
            .iter()
            .flatten()
            .enumerate()
            .map(|(index, output)| QueryPartitionItem {
                output: OutputName::new(output),
                origin: at(&pointer::item(&partitions, index)),
            })
            .collect(),
        order: entry
            .order_by
            .iter()
            .enumerate()
            .map(|(index, item)| order_item(&pointer::item(&orders, index), item))
            .collect(),
        method: entry.method,
        keep: entry.keep,
        origin: at(origin),
    }
}

fn order_item(origin: &str, item: &OrderItem) -> QueryOrderItem {
    QueryOrderItem {
        output: OutputName::new(&item.output),
        direction: item.direction,
        nulls: item.nulls,
        origin: at(origin),
    }
}

fn at(pointer: &str) -> QueryLocation {
    QueryLocation::new(pointer, None)
}

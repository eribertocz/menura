//! The wide-table extension `grouping_sets` as written (SQG-9.1), and its grouping output
//! (SQG-9.3). E2 matches the names of its sets to the dimension outputs (SQG-9.2).

use menura_contracts::types::query::GroupingSetsExtension;
use menura_representations::grouping::GroupingItem;
use menura_representations::names::OutputName;
use menura_representations::origin::QueryLocation;
use menura_representations::query_tree::{
    QueryGroupingSets, QueryMetric, QueryMetricKind, QuerySetName,
};

use crate::pointer;

/// The extension `grouping_sets` of the extension data at index 0, every name of its sets read
/// as an alias, as an `order_by` `output` is (SQG-9.1, E1-5.1).
pub(crate) fn grouping_sets(extension: &GroupingSetsExtension) -> QueryGroupingSets {
    let origin = pointer::extension_member(0, "grouping_sets");
    let sets_origin = format!("{origin}/sets");
    QueryGroupingSets {
        sets: extension
            .sets
            .iter()
            .enumerate()
            .map(|(index, names)| {
                let set_origin = pointer::item(&sets_origin, index);
                names
                    .iter()
                    .enumerate()
                    .map(|(position, name)| QuerySetName {
                        output: OutputName::new(name),
                        origin: at(&pointer::item(&set_origin, position)),
                    })
                    .collect()
            })
            .collect(),
        sets_origin: at(&sets_origin),
        origin: at(&origin),
    }
}

/// The grouping output of `extension` in a query with `dimensions` dimension outputs: a metric
/// column that is `GROUPING (d1, …, dn)` over every dimension output in query order (SQG-9.3).
/// `None` only when a placeholder cannot be written, which never happens.
pub(crate) fn grouping_output(
    extension: &GroupingSetsExtension,
    dimensions: usize,
) -> Option<QueryMetric> {
    let item = GroupingItem::lone_term((0..dimensions).collect())?;
    Some(QueryMetric {
        output_name: OutputName::new(&extension.output),
        kind: QueryMetricKind::Grouping(item),
        origin: at(&pointer::extension_member(0, "grouping_sets/output")),
        literal_origins: Vec::new(),
    })
}

fn at(pointer: &str) -> QueryLocation {
    QueryLocation::new(pointer, None)
}

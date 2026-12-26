//! A block with grouping sets read through parts (SQG-1.2, SQN-4.5): each part is grouped by
//! the grouping sets of the block over its own key columns, and also returns `GROUPING (k)` of
//! each key k, which the join of the parts matches like a key. A subtotal row of one part
//! therefore meets the subtotal row of the same grouping set of the other part, never a group
//! whose key is NULL. The grouping items of the block are evaluated in the part the block reads
//! its keys from, and the block reads them as columns of that part.

use menura_model::expression::Expression;
use menura_representations::columns::OutputColumn;
use menura_representations::grouping::{GroupingItem, GroupingSet, GroupingSets};
use menura_representations::names::OutputName;
use menura_representations::origin::QueryLocation;
use menura_representations::query_tree::{QueryDimension, QueryMetric, QueryMetricKind, QueryTree};

use super::key_name;

/// A column of a part.
type Column = OutputColumn<QueryDimension, QueryMetric>;

/// The grouping of the parts of a block with grouping sets.
pub(super) struct PartGrouping {
    /// The grouping sets of each part, over its key columns, which come first, in order.
    pub(super) sets: GroupingSets,
    /// The column `GROUPING (k)` of each key k, in key order, named after the keys that come
    /// before them: each part returns them right after its keys.
    pub(super) discriminators: Vec<Column>,
    /// The grouping items of the block, for the part its keys are read from.
    pub(super) items: Vec<Column>,
}

/// The grouping of the parts of `tree`, whose `GROUP BY` entries are the dimension items at
/// the output positions `key_positions`; `None` when `tree` has no grouping sets, or when a
/// grouping set or item reads an output that is not an entry.
pub(super) fn part_grouping(tree: &QueryTree, key_positions: &[usize]) -> Option<PartGrouping> {
    let grouping = tree.grouping()?;
    let part_position = |position: &usize| key_positions.iter().position(|key| key == position);
    let sets = grouping
        .sets()
        .iter()
        .map(|set| {
            let keys = set
                .keys()
                .iter()
                .map(part_position)
                .collect::<Option<Vec<_>>>()?;
            Some(GroupingSet::new(keys, set.written().to_owned()))
        })
        .collect::<Option<Vec<_>>>()?;
    let origin = tree.relation()?.origin.clone();
    let count = key_positions.len();
    let discriminators = (0..count)
        .map(|key| {
            let item = GroupingItem::new(GroupingItem::placeholder(0)?, vec![vec![key]]);
            Some(grouping_column(
                item,
                &key_name(count.saturating_add(key).saturating_add(1)),
                &origin,
            ))
        })
        .collect::<Option<Vec<_>>>()?;
    let items = items(tree, &part_position)?;
    Some(PartGrouping {
        sets: GroupingSets::new(sets)?,
        discriminators,
        items,
    })
}

/// The grouping items of `tree`, each `GROUPING (…)` term reading the key columns of a part
/// through `part_position`, named [`item_name`] of their number.
fn items(
    tree: &QueryTree,
    part_position: &impl Fn(&usize) -> Option<usize>,
) -> Option<Vec<Column>> {
    grouping_items(tree)
        .enumerate()
        .map(|(index, (item, origin))| {
            let calls = item
                .calls()
                .iter()
                .map(|arguments| arguments.iter().map(part_position).collect())
                .collect::<Option<Vec<_>>>()?;
            let part_item = GroupingItem::new(item.expression().clone(), calls);
            Some(grouping_column(
                part_item,
                &item_name(index.saturating_add(1)),
                origin,
            ))
        })
        .collect()
}

/// The grouping items of `tree`, in output order, each with its origin.
fn grouping_items(tree: &QueryTree) -> impl Iterator<Item = (&GroupingItem, &QueryLocation)> {
    tree.columns().iter().filter_map(|column| match column {
        OutputColumn::Metric(QueryMetric {
            kind: QueryMetricKind::Grouping(item),
            origin,
            ..
        }) => Some((item, origin)),
        _ => None,
    })
}

/// The output name, in a part, of the grouping item `number` of the block, from 1.
pub(super) fn item_name(number: usize) -> String {
    format!("menura.grouping_{number}")
}

/// The metric column `name` that evaluates `item`.
fn grouping_column(item: GroupingItem, name: &str, origin: &QueryLocation) -> Column {
    OutputColumn::Metric(QueryMetric {
        kind: QueryMetricKind::Grouping(item),
        output_name: OutputName::new(name),
        origin: origin.clone(),
        literal_origins: Vec::new(),
    })
}

/// The output positions of the dimension items `keys` among the columns of `tree`.
pub(super) fn key_positions(tree: &QueryTree, keys: &[(QueryDimension, Expression)]) -> Vec<usize> {
    keys.iter()
        .filter_map(|(key, _)| {
            tree.columns().iter().position(
                |column| matches!(column, OutputColumn::Dimension(dimension) if dimension == key),
            )
        })
        .collect()
}

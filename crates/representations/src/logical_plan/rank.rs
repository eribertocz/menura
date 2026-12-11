//! The ranks a `Rank` node adds to its rows (RNK-6.2).

use menura_contracts::types::query::RankMethod;

use super::items::SortItem;
use crate::names::ColumnName;

/// One rank column of a `Rank` node: the rank of RNK-4.4 of each row among the rows of its
/// partition, a 64-bit signed integer, never NULL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RankColumn {
    /// The column it adds.
    pub name: ColumnName,
    /// The columns of the input whose values group the rows, each once; none for one group
    /// (RNK-4.2).
    pub partition_by: Vec<ColumnName>,
    /// The columns of the input the rows are ranked by, each once, in order: at least one
    /// (RNK-4.3).
    pub order_by: Vec<SortItem>,
    /// How peers are numbered (RNK-4.4).
    pub method: RankMethod,
}

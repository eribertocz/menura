//! The query tree: the output of E1 (E1-5), with every element as written and its origin.

mod elements;
mod joins;
mod reference;
#[cfg(test)]
mod tests;

pub use elements::{
    QueryDateRange, QueryDimension, QueryDimensionKind, QueryFilter, QueryLimit, QueryMetric,
    QueryMetricKind, QueryOrderItem, QueryPartitionItem, QueryPath, QueryRanking, QueryRelation,
    QueryWindowedCall, TimeGrainChoice,
};
pub use joins::{QueryJoin, QueryJoinCondition, RelationJoinKind, paddable};
pub use reference::{QueryReference, ReferencePart};

use crate::columns::{Columns, OutputColumn};
use crate::time::QueryTime;

/// The elements of a query tree other than its output columns (E1-5).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QueryTreeParts {
    /// The filters, in the order written: `filter`, then the `filters` extension.
    pub filters: Vec<QueryFilter>,
    /// The `time_grains` entries, in the order written.
    pub time_grains: Vec<TimeGrainChoice>,
    /// The date range, when written.
    pub date_range: Option<QueryDateRange>,
    /// The relationships chosen by the query, in the order written.
    pub paths: Vec<QueryPath>,
    /// The ordering terms, in the order written; empty when the query has none.
    pub order: Vec<QueryOrderItem>,
    /// The row limit, when written.
    pub limit: Option<QueryLimit>,
    /// The `rankings` entries, in the order written; empty when the query has none (RNK-2).
    pub rankings: Vec<QueryRanking>,
    /// SQL form: the joins of `FROM` after its first relation, in text order; empty for a
    /// query without a join (SQJ-2).
    pub joins: Vec<QueryJoin>,
}

/// A parsed query (E1-5): its output columns in output order, and its other elements.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryTree {
    columns: Columns<QueryDimension, QueryMetric>,
    relation: Option<QueryRelation>,
    time: QueryTime,
    parts: QueryTreeParts,
}

impl QueryTree {
    /// The tree of a wide-table query: its columns are the dimensions, then the metrics
    /// (E1-5 "Column order").
    #[must_use]
    pub fn wide_table(
        dimensions: Vec<QueryDimension>,
        metrics: Vec<QueryMetric>,
        time: QueryTime,
        parts: QueryTreeParts,
    ) -> Self {
        Self {
            columns: Columns::dimensions_then_metrics(dimensions, metrics),
            relation: None,
            time,
            parts,
        }
    }

    /// The tree of a SQL-form query over `relation`: its columns are in `SELECT` order (E1-5
    /// "Column order").
    #[must_use]
    pub fn in_select_order(
        relation: QueryRelation,
        columns: Vec<OutputColumn<QueryDimension, QueryMetric>>,
        time: QueryTime,
        parts: QueryTreeParts,
    ) -> Self {
        Self {
            columns: Columns::in_select_order(columns),
            relation: Some(relation),
            time,
            parts,
        }
    }

    /// The output columns, in output order.
    #[must_use]
    pub fn columns(&self) -> &Columns<QueryDimension, QueryMetric> {
        &self.columns
    }

    /// SQL form: the `FROM` relation; `None` for the wide-table form.
    #[must_use]
    pub fn relation(&self) -> Option<&QueryRelation> {
        self.relation.as_ref()
    }

    /// SQL form: the joins of `FROM` after its first relation, in text order; empty for a query
    /// without a join and for the wide-table form (SQJ-2).
    #[must_use]
    pub fn joins(&self) -> &[QueryJoin] {
        &self.parts.joins
    }

    /// The time zone and the reference time.
    #[must_use]
    pub fn time(&self) -> &QueryTime {
        &self.time
    }

    /// The `time_grains` entries, in the order written (QRY-4.1).
    #[must_use]
    pub fn time_grains(&self) -> &[TimeGrainChoice] {
        &self.parts.time_grains
    }

    /// The filters, in the order written.
    #[must_use]
    pub fn filters(&self) -> &[QueryFilter] {
        &self.parts.filters
    }

    /// The date range, when written.
    #[must_use]
    pub fn date_range(&self) -> Option<&QueryDateRange> {
        self.parts.date_range.as_ref()
    }

    /// The relationships chosen by the query, in the order written.
    #[must_use]
    pub fn paths(&self) -> &[QueryPath] {
        &self.parts.paths
    }

    /// The ordering terms, in the order written.
    #[must_use]
    pub fn order(&self) -> &[QueryOrderItem] {
        &self.parts.order
    }

    /// The row limit, when written.
    #[must_use]
    pub fn limit(&self) -> Option<&QueryLimit> {
        self.parts.limit.as_ref()
    }

    /// The `rankings` entries, in the order written (RNK-2). Their rank outputs follow the
    /// output columns (RNK-3.5).
    #[must_use]
    pub fn rankings(&self) -> &[QueryRanking] {
        &self.parts.rankings
    }
}

//! The query tree: the output of E1 (E1-5), with every element as written and its origin.

mod elements;
mod grouping_extension;
mod join_tree;
#[cfg(test)]
mod join_tree_tests;
mod joins;
mod nesting;
mod reference;
#[cfg(test)]
mod tests;

pub use elements::{
    QueryDateRange, QueryDimension, QueryDimensionKind, QueryFilter, QueryLimit, QueryMetric,
    QueryMetricKind, QueryOrderItem, QueryPartitionItem, QueryPath, QueryRanking, QueryRelation,
    QueryWindowedCall, TimeGrainChoice,
};
pub use grouping_extension::{QueryGroupingSets, QuerySetName};
pub use join_tree::{JoinSides, QueryUsing, QueryUsingName, join_order, paddable_relations};
pub use joins::{QueryJoin, QueryJoinCondition, RelationJoinKind, paddable};
pub use nesting::{
    Correlation, NestedRelation, QueryCte, QueryNesting, QueryWindow, QueryWindowOrder,
    ScalarSubquery, SetOperationQuery, SubqueryClause,
};
pub use reference::{QueryReference, ReferencePart};

use menura_contracts::types::common::ResultBinding;

use crate::columns::{Columns, OutputColumn};
use crate::grouping::GroupingSets;
use crate::names::OutputName;
use crate::time::QueryTime;

/// The elements of a query tree other than its output columns (E1-5).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct QueryTreeParts {
    /// The filters, in the order written: the query filter (QRY-3.4), then the `filters`
    /// extension (QRY-4.4).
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
    /// SQL form: the nested queries of the block, its `HAVING` and the `AGG(…)` terms it does
    /// not return; `None` for a block without any (SQN).
    pub nesting: Option<Box<QueryNesting>>,
    /// SQL form: the grouping sets in their order, when `GROUP BY` has a grouping element of
    /// SQG-2; `None` otherwise (E1-5 "Grouping sets").
    pub grouping: Option<GroupingSets>,
    /// Wide-table form: the extension `grouping_sets` as written (SQG-9.1); `None` otherwise.
    /// E1 adds its grouping output as the last metric column (SQG-9.3).
    pub grouping_extension: Option<QueryGroupingSets>,
}

/// A parsed query (E1-5): its output columns in output order, and its other elements.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryTree {
    columns: Columns<QueryDimension, QueryMetric>,
    relation: Option<QueryRelation>,
    time: QueryTime,
    parts: QueryTreeParts,
    result_binding: ResultBinding,
    aliases: Vec<Option<OutputName>>,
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
            result_binding: ResultBinding::Sql,
            aliases: Vec::new(),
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
            result_binding: ResultBinding::Sql,
            aliases: Vec::new(),
        }
    }

    /// The same tree under the result binding `binding` (QRY-8), with `aliases`, the alias as
    /// written of each output column, in output order, or `None` for a column without one. A
    /// tree is built under the SQL result binding, without aliases.
    ///
    /// ```
    /// use menura_contracts::types::common::ResultBinding;
    /// use menura_representations::query_tree::{QueryTree, QueryTreeParts};
    /// use menura_representations::time::{QueryTime, TimeZoneName};
    /// let time = QueryTime {
    ///     time_zone: TimeZoneName::new("UTC"),
    ///     reference_time: None,
    ///     reference_date: None,
    /// };
    /// let tree = QueryTree::wide_table(Vec::new(), Vec::new(), time, QueryTreeParts::default());
    /// assert_eq!(tree.result_binding(), ResultBinding::Sql);
    /// let tree = tree.with_result_binding(ResultBinding::Json, Vec::new());
    /// assert_eq!(tree.result_binding(), ResultBinding::Json);
    /// ```
    #[must_use]
    pub fn with_result_binding(
        self,
        binding: ResultBinding,
        aliases: Vec<Option<OutputName>>,
    ) -> Self {
        Self {
            result_binding: binding,
            aliases,
            ..self
        }
    }

    /// The same tree with `nesting`, its nested queries, `HAVING` and hidden metrics (SQN).
    #[must_use]
    pub fn with_nesting(mut self, nesting: Option<QueryNesting>) -> Self {
        self.parts.nesting = nesting.map(Box::new);
        self
    }

    /// The result binding the output names follow (QRY-8).
    #[must_use]
    pub fn result_binding(&self) -> ResultBinding {
        self.result_binding
    }

    /// The alias as written of the output column at `position`, in output order; `None` for a
    /// column without one, or when the tree records no aliases (QRY-8.3).
    #[must_use]
    pub fn alias(&self, position: usize) -> Option<&OutputName> {
        self.aliases.get(position).and_then(Option::as_ref)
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

    /// SQL form: the nested queries of the block, its `HAVING` and the `AGG(…)` terms it does
    /// not return; `None` for a block without any (SQN).
    #[must_use]
    pub fn nesting(&self) -> Option<&QueryNesting> {
        self.parts.nesting.as_deref()
    }

    /// SQL form: the grouping sets in their order, when `GROUP BY` has a grouping element of
    /// SQG-2 (SQG-2.3); `None` otherwise.
    #[must_use]
    pub fn grouping(&self) -> Option<&GroupingSets> {
        self.parts.grouping.as_ref()
    }

    /// Wide-table form: the extension `grouping_sets` as written (SQG-9.1); `None` otherwise.
    #[must_use]
    pub fn grouping_extension(&self) -> Option<&QueryGroupingSets> {
        self.parts.grouping_extension.as_ref()
    }

    /// The `rankings` entries, in the order written (RNK-2). Their rank outputs follow the
    /// output columns (RNK-3.5).
    #[must_use]
    pub fn rankings(&self) -> &[QueryRanking] {
        &self.parts.rankings
    }
}

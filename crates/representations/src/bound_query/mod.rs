//! The bound query: the output of E2 (E2-2). Every reference points to a model element, and
//! every authorization decision and the authorized subgraph are recorded.

mod authorization;
mod elements;
mod joins;
mod subgraph;
#[cfg(test)]
mod subgraph_tests;
#[cfg(test)]
mod tests;

pub use authorization::{AuthorizationDecision, AuthorizationRule, AuthorizedObject};
pub use elements::{
    BoundDateRange, BoundDimension, BoundDimensionKind, BoundFilter, BoundMetric, BoundMetricKind,
    BoundOrderItem, BoundPath, BoundRanking, MetricPath,
};
pub use joins::{BoundJoin, BoundJoins, BoundRelation, JoinedDimension, relation_reference};
pub use subgraph::{AuthorizedSubgraph, DatasetRule, RelationshipRule, SubgraphIndex};

use menura_contracts::types::common::ResultBinding;

use crate::columns::{Columns, OutputColumn};
use crate::grouping::GroupingSets;
use crate::origin::QueryLocation;
use crate::query_tree::QueryLimit;
use crate::result_names::{ResultName, first_repeated_name};
use crate::time::QueryTime;

/// The elements of a bound query other than its output columns.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BoundQueryParts {
    /// The filters, in the order of the query tree, each assigned to its datasets.
    pub filters: Vec<BoundFilter>,
    /// The date range, with its bounds resolved, when the query has one.
    pub date_range: Option<BoundDateRange>,
    /// The relationships chosen by the query, in the order of the query tree.
    pub paths: Vec<BoundPath>,
    /// The ordering terms, in the order of the query tree.
    pub order: Vec<BoundOrderItem>,
    /// The row limit, when the query has one.
    pub limit: Option<QueryLimit>,
    /// The `rankings` entries, in the order of the query tree; empty without (RNK-2).
    pub rankings: Vec<BoundRanking>,
    /// Every authorization decision, in the order taken (E2-4.7).
    pub authorization: Vec<AuthorizationDecision>,
    /// The authorized subgraph (E2-4.8).
    pub subgraph: AuthorizedSubgraph,
    /// SQL form with a join: its relations and joins (SQJ-3); `None` otherwise.
    pub joins: Option<BoundJoins>,
    /// SQL form: the grouping sets in their order (SQG-2.3), when `GROUP BY` has a grouping
    /// element of SQG-2; `None` otherwise.
    pub grouping: Option<GroupingSets>,
}

/// A query whose every name is resolved and authorized (E2-2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BoundQuery {
    columns: Columns<BoundDimension, BoundMetric>,
    time: QueryTime,
    parts: BoundQueryParts,
    json_names: Option<Vec<ResultName>>,
}

impl BoundQuery {
    /// The bound query with output `columns`, in the order of the query tree, the time zone
    /// and reference time of the query tree, and `parts`.
    #[must_use]
    pub fn new(
        columns: Columns<BoundDimension, BoundMetric>,
        time: QueryTime,
        parts: BoundQueryParts,
    ) -> Self {
        Self {
            columns,
            time,
            parts,
            json_names: None,
        }
    }

    /// The same query under the JSON result binding (QRY-8.3), with `names`, the name and
    /// `expression` of each output column, in output order. A query is built under the SQL
    /// result binding.
    #[must_use]
    pub fn with_json_names(self, names: Vec<ResultName>) -> Self {
        Self {
            json_names: Some(names),
            ..self
        }
    }

    /// The result binding the output names follow (QRY-8).
    #[must_use]
    pub fn result_binding(&self) -> ResultBinding {
        match self.json_names {
            Some(_) => ResultBinding::Json,
            None => ResultBinding::Sql,
        }
    }

    /// The name of every result column, in output order: the output columns, under the result
    /// binding of the query (QRY-8.1, QRY-8.3), then the rank outputs, which keep their names
    /// and have no `expression` (RNK-3.5).
    #[must_use]
    pub fn result_names(&self) -> Vec<ResultName> {
        let ranks = self
            .parts
            .rankings
            .iter()
            .map(|ranking| plain_name(ranking.output_name.as_str()));
        self.column_result_names()
            .into_iter()
            .chain(ranks)
            .collect()
    }

    /// The later output column of the first pair of output columns whose result names are
    /// equal, compared as E2-5.5 states, with its result name; `None` when every name is
    /// distinct. A rank output never shares a name: E2 reports it (RNK-3.4).
    #[must_use]
    pub fn repeated_output_name(&self) -> Option<(String, QueryLocation)> {
        let names = self.column_result_names();
        let (_, later) = first_repeated_name(&names)?;
        self.columns
            .iter()
            .zip(names)
            .nth(later)
            .map(|(column, name)| (name.name, column_origin(column).clone()))
    }

    /// The result name of each output column, in output order, under the result binding of
    /// the query.
    fn column_result_names(&self) -> Vec<ResultName> {
        match &self.json_names {
            Some(names) => names.clone(),
            None => self
                .columns
                .iter()
                .map(|column| plain_name(column_output_name(column)))
                .collect(),
        }
    }

    /// The time zone and the reference time, which resolve relative ranges (QRY-4.2) and
    /// truncate time grains (E6-5.2).
    #[must_use]
    pub fn time(&self) -> &QueryTime {
        &self.time
    }

    /// The output columns, in output order.
    #[must_use]
    pub fn columns(&self) -> &Columns<BoundDimension, BoundMetric> {
        &self.columns
    }

    /// The filters, each assigned to its datasets.
    #[must_use]
    pub fn filters(&self) -> &[BoundFilter] {
        &self.parts.filters
    }

    /// The date range, when the query has one.
    #[must_use]
    pub fn date_range(&self) -> Option<&BoundDateRange> {
        self.parts.date_range.as_ref()
    }

    /// The relationships chosen by the query.
    #[must_use]
    pub fn paths(&self) -> &[BoundPath] {
        &self.parts.paths
    }

    /// The ordering terms.
    #[must_use]
    pub fn order(&self) -> &[BoundOrderItem] {
        &self.parts.order
    }

    /// The row limit, when the query has one.
    #[must_use]
    pub fn limit(&self) -> Option<&QueryLimit> {
        self.parts.limit.as_ref()
    }

    /// The `rankings` entries, in the order of the query tree (RNK-2). The rank output of the
    /// entry at index i is output position `columns().iter().count() + i` (RNK-3.5).
    #[must_use]
    pub fn rankings(&self) -> &[BoundRanking] {
        &self.parts.rankings
    }

    /// Every authorization decision, in the order taken (E2-4.7).
    #[must_use]
    pub fn authorization(&self) -> &[AuthorizationDecision] {
        &self.parts.authorization
    }

    /// SQL form with a join: its relations and joins (SQJ-3); `None` for every other query.
    #[must_use]
    pub fn joins(&self) -> Option<&BoundJoins> {
        self.parts.joins.as_ref()
    }

    /// SQL form: the grouping sets in their order (SQG-2.3), when `GROUP BY` has a grouping
    /// element of SQG-2; `None` otherwise.
    #[must_use]
    pub fn grouping(&self) -> Option<&GroupingSets> {
        self.parts.grouping.as_ref()
    }

    /// The parts of the query other than its output columns.
    #[must_use]
    pub fn parts(&self) -> &BoundQueryParts {
        &self.parts
    }

    /// The authorized subgraph (E2-4.8).
    #[must_use]
    pub fn subgraph(&self) -> &AuthorizedSubgraph {
        &self.parts.subgraph
    }
}

/// The output name of `column` (E1-5.1).
fn column_output_name(column: &OutputColumn<BoundDimension, BoundMetric>) -> &str {
    match column {
        OutputColumn::Dimension(dimension) => dimension.output_name.as_str(),
        OutputColumn::Metric(metric) => metric.output_name.as_str(),
    }
}

/// Where `column` is written in the query.
fn column_origin(column: &OutputColumn<BoundDimension, BoundMetric>) -> &QueryLocation {
    match column {
        OutputColumn::Dimension(dimension) => &dimension.origin,
        OutputColumn::Metric(metric) => &metric.origin,
    }
}

/// The result name `name`, without an `expression`.
fn plain_name(name: &str) -> ResultName {
    ResultName {
        name: name.to_owned(),
        expression: None,
    }
}

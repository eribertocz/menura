//! The elements of a query tree (E1-5), each as written with its origin.

use menura_contracts::types::common::Grain;
use menura_contracts::types::query::{DateBounds, Direction, NullsOrder, RankMethod};
use menura_model::expression::{Expression, Identifier};

use super::reference::QueryReference;
use crate::grouping::GroupingItem;
use crate::names::OutputName;
use crate::origin::QueryLocation;

/// SQL form: the one `FROM` relation, `<model>.<dataset> [[AS] alias]`, as written (E1-4
/// "FROM", QRY-5.1). E2 checks the model name (E1-4.9).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryRelation {
    /// The model name, as written.
    pub model: Identifier,
    /// The dataset name, as written.
    pub dataset: Identifier,
    /// The alias, when written.
    pub alias: Option<Identifier>,
    /// Where it is written.
    pub origin: QueryLocation,
}

/// A requested dimension.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryDimension {
    /// What the dimension reads.
    pub kind: QueryDimensionKind,
    /// Its output name (E1-5.1).
    pub output_name: OutputName,
    /// Where it is written.
    pub origin: QueryLocation,
}

/// What a dimension reads.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueryDimensionKind {
    /// A field reference. Its time grain, when written, is in the tree's time grains: E2 matches
    /// grains to dimensions (QRY-4.1).
    Field {
        /// The field, as written.
        reference: QueryReference,
    },
    /// SQL form: a scalar expression over fields of one dataset.
    Expression(Expression),
}

/// A `time_grains` entry, as written (QRY-4.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeGrainChoice {
    /// The dimension it applies to, as written.
    pub dimension: QueryReference,
    /// The grain.
    pub grain: Grain,
    /// Where it is written.
    pub origin: QueryLocation,
}

/// A requested metric.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryMetric {
    /// The metric.
    pub kind: QueryMetricKind,
    /// Its output name (E1-5.1).
    pub output_name: OutputName,
    /// Where it is written.
    pub origin: QueryLocation,
    /// Where each located literal (E0F-3.1, E0F-12.4) of an inline expression is written, in written order, so
    /// that a problem located at a literal gives its line and column (E0F-3.1); empty for a
    /// reference, and when the text gives no line and column.
    pub literal_origins: Vec<QueryLocation>,
}

/// How a metric is requested.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum QueryMetricKind {
    /// A reference to a metric of the model, as written.
    Reference(QueryReference),
    /// An inline expression over metrics.
    Inline(Expression),
    /// SQL form: a grouping item, an expression over `GROUPING (…)` terms (SQG-3.2).
    Grouping(GroupingItem),
}

impl QueryMetricKind {
    /// The grouping item of a metric that is one (SQG-3.2).
    #[must_use]
    pub fn grouping_item(&self) -> Option<&GroupingItem> {
        match self {
            Self::Grouping(item) => Some(item),
            Self::Reference(_) | Self::Inline(_) => None,
        }
    }
}

/// A filter: a parsed expression, assigned to its datasets in E2.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryFilter {
    /// The parsed expression. Each windowed call stands as `COALESCE(NULL, operands…)`, which
    /// reads the expressions the call reads, in written order (E1-3.2).
    pub expression: Expression,
    /// The windowed calls of the filter, in the order their window clauses close (E1-3.2). A filter with one is
    /// rejected as `E_WINDOW_IN_WHERE` (E2-5 row 7), after the rows before it have read the
    /// expression.
    pub windowed_calls: Vec<QueryWindowedCall>,
    /// Where it is written.
    pub origin: QueryLocation,
    /// Where each located literal (E0F-3.1, E0F-12.4) of the expression is written, in written order, so that a
    /// problem located at a literal gives its line and column (E0F-3.1); empty when the text
    /// gives no line and column, as in the wide-table form.
    pub literal_origins: Vec<QueryLocation>,
}

/// A call with `OVER (…)` in a filter (E0F-2.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryWindowedCall {
    /// The call and its window clause, as written.
    pub text: String,
}

/// A date range on a dimension, as written (QRY-4.2); E2 resolves a relative one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryDateRange {
    /// The dimension, as written.
    pub dimension: QueryReference,
    /// The absolute bounds or the relative range, as written.
    pub bounds: DateBounds,
    /// Where it is written.
    pub origin: QueryLocation,
}

/// A relationship path chosen by the query (QRY-4.3), as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryPath {
    from: QueryReference,
    to: QueryReference,
    relationships: Vec<QueryReference>,
    origin: QueryLocation,
}

impl QueryPath {
    /// The path from `from` to `to` through `relationships`, in order. Returns `None` when
    /// `relationships` is empty: a path names at least one relationship (QRY-4.3).
    #[must_use]
    pub fn new(
        from: QueryReference,
        to: QueryReference,
        relationships: Vec<QueryReference>,
        origin: QueryLocation,
    ) -> Option<Self> {
        (!relationships.is_empty()).then_some(Self {
            from,
            to,
            relationships,
            origin,
        })
    }

    /// The starting dataset, as written.
    #[must_use]
    pub fn from(&self) -> &QueryReference {
        &self.from
    }

    /// The ending dataset, as written.
    #[must_use]
    pub fn to(&self) -> &QueryReference {
        &self.to
    }

    /// The relationships, in order: at least one.
    #[must_use]
    pub fn relationships(&self) -> &[QueryReference] {
        &self.relationships
    }

    /// Where it is written.
    #[must_use]
    pub fn origin(&self) -> &QueryLocation {
        &self.origin
    }
}

/// One ordering term (QRY-4.5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryOrderItem {
    /// The output column it orders by, as written.
    pub output: OutputName,
    /// The direction.
    pub direction: Direction,
    /// Where NULLs go.
    pub nulls: NullsOrder,
    /// Where it is written.
    pub origin: QueryLocation,
}

/// The row limit (QRY-4.6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryLimit {
    /// The maximum number of rows.
    pub rows: u64,
    /// Where it is written.
    pub origin: QueryLocation,
}

/// A `rankings` entry, as written (RNK-2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryRanking {
    /// The output name of the rank column, read as an alias (RNK-2.1, E1-5.1).
    pub output: OutputName,
    /// Where `output` is written.
    pub output_origin: QueryLocation,
    /// The `partition_by` items, in the order written; empty when absent (RNK-2.2).
    pub partition_by: Vec<QueryPartitionItem>,
    /// The `order_by` items, in the order written: at least one (RNK-2.3).
    pub order: Vec<QueryOrderItem>,
    /// How peers are numbered (RNK-2.4).
    pub method: RankMethod,
    /// The `keep` value, when written (RNK-2.5).
    pub keep: Option<u64>,
    /// Where the entry is written.
    pub origin: QueryLocation,
}

/// A `partition_by` item of a `rankings` entry, as written (RNK-2.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryPartitionItem {
    /// The output name it names, as written.
    pub output: OutputName,
    /// Where it is written.
    pub origin: QueryLocation,
}

//! SQL form: the nested queries of a block (SQN): its common table expressions, the nested
//! relations of its `FROM`, its scalar subqueries, its `HAVING` condition and the `AGG(…)` terms
//! it evaluates without returning them (SQN-1.2, SQN-2, SQN-4.3).
//!
//! A block is a query tree. A nested relation keeps its place among the relations of `FROM`, and
//! a scalar subquery stands in the expression that contains it as a reference to the column it
//! yields, qualified by [`QueryNesting::subquery_qualifier`] and named by its number from 1.

use menura_contracts::types::query::{Direction, NullsOrder};
use menura_model::expression::{Expression, Identifier, Reference};

use super::QueryTree;
use super::elements::{QueryDimension, QueryFilter, QueryMetric};
use crate::logical_plan::{SetOperator, WindowFrame, WindowFunction};
use crate::origin::QueryLocation;

/// The nested queries of one block (SQN-1.2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryNesting {
    /// Top-level block only: the common table expressions of the `WITH` clause, in text order
    /// (SQN-2.1); empty otherwise.
    pub ctes: Vec<QueryCte>,
    /// One entry per relation of `FROM`, in text order: `None` for a model relation (SQJ-2).
    pub relations: Vec<Option<NestedRelation>>,
    /// The scalar subqueries of the block, in text order of their opening parenthesis (SQN-2.5).
    pub subqueries: Vec<ScalarSubquery>,
    /// The qualifier of the references that stand for the scalar subqueries: a delimited
    /// identifier that no relation of the statement writes.
    pub subquery_qualifier: String,
    /// The `HAVING` condition, when written (SQN-4.3).
    pub having: Option<QueryFilter>,
    /// The `AGG(…)` expressions of `ORDER BY` that no `SELECT` item returns (SQN-4.2), each
    /// evaluated like a metric item and named by the ordering term that reads it.
    pub hidden_metrics: Vec<QueryMetric>,
    /// The `ORDER BY` items of an unaggregated block that no `SELECT` item returns (SQN-4.9),
    /// each evaluated like a value item and named by the ordering term that reads it.
    pub hidden_dimensions: Vec<QueryDimension>,
    /// Whether the block is unaggregated: no `GROUP BY`, `HAVING`, aggregate or `AGG(…)` term
    /// outside a window function or a scalar subquery (SQN-1.3); such a block returns one row
    /// for each row of its `FROM` (SQN-4.4).
    pub unaggregated: bool,
    /// The window functions of its `SELECT` items, in text order (SQN-6). The n-th stands in
    /// its item as the reference `"<qualifier>"."wn"`, n from 1.
    pub windows: Vec<QueryWindow>,
    /// Whether the block is `SELECT DISTINCT` (SQN-5.4).
    pub distinct: bool,
}

/// One common table expression (SQN-2.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryCte {
    /// Its name, as written.
    pub name: Identifier,
    /// Its query: a block, with its `ORDER BY` and `LIMIT`.
    pub query: QueryTree,
    /// Where its name is written.
    pub origin: QueryLocation,
}

/// A relation of `FROM` that is not a model relation (SQN-2.2, SQN-2.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NestedRelation {
    /// A reference to the common table expression at this index of the `WITH` clause.
    Cte(usize),
    /// A relation of one part that names no common table expression in scope (SQN-2.2).
    Unknown(Identifier),
    /// A derived table: its query, with its `ORDER BY` and `LIMIT` (SQN-2.3).
    Derived(Box<QueryTree>),
    /// A set operation, the one relation of the block that returns its columns under the
    /// output names of its first operand and applies its `ORDER BY` and `LIMIT` (SQN-5).
    SetOperation(Box<SetOperationQuery>),
}

/// A set operation over two queries (SQN-5.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SetOperationQuery {
    /// Its operator.
    pub operator: SetOperator,
    /// Whether it is the `ALL` form; `false` for the `DISTINCT` form, the default.
    pub all: bool,
    /// Its left operand: a block, or the block of a set operation, with its own `ORDER BY` and
    /// `LIMIT` when it is written in parentheses.
    pub left: Box<QueryTree>,
    /// Its right operand, as the left one.
    pub right: Box<QueryTree>,
    /// Where its operator is written.
    pub origin: QueryLocation,
}

/// A scalar subquery (SQN-2.5).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScalarSubquery {
    /// Its block: one aggregated block, with exactly one `SELECT` item, whose `WHERE` no
    /// longer has the correlation conjuncts (SQN-3.5).
    pub query: QueryTree,
    /// Its correlations, in text order (SQN-2.6).
    pub correlations: Vec<Correlation>,
    /// The clause of the containing block that it is written in.
    pub clause: SubqueryClause,
    /// Where its opening parenthesis is written.
    pub origin: QueryLocation,
}

/// The clause of the containing block a scalar subquery is written in (SQN-2.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SubqueryClause {
    /// A `SELECT` item.
    Select,
    /// `WHERE`.
    Where,
    /// `HAVING`.
    Having,
}

/// A conjunct `inner = outer` of a scalar subquery's `WHERE` (SQN-2.6).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Correlation {
    /// The side that reads the subquery's own relations: its correlation key (SQN-3.5).
    pub inner: Reference,
    /// The side that reads a relation of the containing block.
    pub outer: Reference,
}

/// A window function of a block (SQN-6.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryWindow {
    /// The function.
    pub function: WindowFunction,
    /// Its arguments: `x` for the offset, value and aggregate functions, then the `default`
    /// of `LAG` and `LEAD` when written; none otherwise.
    pub arguments: Vec<Expression>,
    /// The expressions of its `PARTITION BY`, in order.
    pub partition: Vec<Expression>,
    /// The items of its `ORDER BY`, in order.
    pub order: Vec<QueryWindowOrder>,
    /// Its frame; `None` for the default of standard SQL (SQN-6.3).
    pub frame: Option<WindowFrame>,
    /// Where its function name is written.
    pub origin: QueryLocation,
}

/// An item of the `ORDER BY` of a window function.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryWindowOrder {
    /// The expression it orders by.
    pub expression: Expression,
    /// The direction.
    pub direction: Direction,
    /// Where NULLs go, as written or by the default of E1-4.10: NULL sorts as the largest
    /// value (SQN-6.4).
    pub nulls: NullsOrder,
}

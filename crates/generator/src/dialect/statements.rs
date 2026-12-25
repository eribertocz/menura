//! The pieces of a statement that a dialect writes its own way: select items, the end of the
//! statement, raised errors, orderings, null-safe equalities, aggregates the steps add, and the
//! shapes the dialect can or cannot join and union on (E6-4, E6-7).

use menura_contracts::types::common::LogicalType;
use menura_contracts::types::query::RankMethod;
use menura_model::internal_model::NormalizedName;
use menura_representations::logical_plan::WindowFunction;

use crate::error::GenerateError;

/// How a dialect writes the parts of a statement that are not expressions of the query.
pub trait DialectStatements {
    /// The select item that reads the column `column` of the relation `relation` of the
    /// `FROM` under its own name, both quoted identifiers: `relation.column` by default.
    fn select_column(&self, relation: &str, column: &str) -> String {
        format!("{relation}.{column}")
    }

    /// The lines after the last clause of the statement, such as its settings; none by
    /// default.
    fn statement_end(&self) -> Vec<String> {
        Vec::new()
    }

    /// A value that raises the error `message` when `condition` holds (E6-4.6a, ADD-4).
    fn raise(&self, condition: &str, message: &str) -> String;

    /// A value that raises the error of the first violation `first`, the least violation
    /// message of a group, for `metric` (ADD-4.4).
    fn raise_first_condition(&self, first: &str, metric: &NormalizedName) -> String;

    /// The message of `error` as the dialect reports it (E6-01, `E_UNSUPPORTED_QUERY`);
    /// `None` when the dialect reports no such error.
    fn error_message(&self, error: &GenerateError) -> Option<String>;

    /// The terms of an `ORDER BY` of the statement on `column`, of `logical_type`, with its
    /// `direction` and `nulls` placement (E6-4.8).
    fn sort_terms(
        &self,
        column: &str,
        logical_type: &LogicalType,
        direction: &str,
        nulls: &str,
    ) -> String;

    /// The terms of the `ORDER BY` of a window function on `column` (E6-4.8).
    fn window_sort_terms(
        &self,
        column: &str,
        logical_type: &LogicalType,
        direction: &str,
        nulls: &str,
    ) -> String;

    /// The terms of the `PARTITION BY` of a window function on `column`.
    fn partition_terms(&self, column: &str, logical_type: &LogicalType) -> String;

    /// The call of the window function `function` with the written `arguments` and, for
    /// `NTILE`, `NTH_VALUE`, `LAG` and `LEAD`, its written `count`, before its `OVER`
    /// (SQN-6.1).
    fn window_call(
        &self,
        function: WindowFunction,
        arguments: &[String],
        count: Option<&str>,
    ) -> String;

    /// The frame clause of a window of `function`, whose written frame is `frame`: `frame`
    /// by default, which a dialect replaces when its call of `function` needs another frame to
    /// mean what SQN-6 states.
    fn window_frame(&self, _function: WindowFunction, frame: Option<String>) -> Option<String> {
        frame
    }

    /// The ranking function of `method` (RNK-2.4).
    fn rank_function(&self, method: RankMethod) -> &'static str;

    /// The ranking `value` cast to the rank column type `logical_type` (E6-4.5); `None` when
    /// the dialect has no type for it.
    fn rank_cast(&self, value: &str, logical_type: &LogicalType) -> Option<String>;

    /// `left` equal to `right`, two NULL being equal (E4-5.0a), as a join condition.
    fn join_not_distinct(&self, left: &str, right: &str) -> String;

    /// The count of the rows of a group, zero for an empty group.
    fn count_rows(&self) -> String;

    /// The count of the rows of a group as a signed 64-bit integer, zero for an empty group: the
    /// row count of the periodic check (VAL-2.16a).
    fn signed_row_count(&self) -> String;

    /// The count of the rows of a group, as a `HAVING` condition reads it.
    fn count_all(&self) -> String;

    /// The least of `value` over a group.
    fn minimum(&self, value: &str) -> String;

    /// The least of `value` over a group, NULL when the group has no value.
    fn minimum_or_null(&self, value: &str) -> String;

    /// The greatest of `value` over a group, NULL when the group has no value.
    fn maximum_or_null(&self, value: &str) -> String;

    /// The keyword of a union that removes duplicate rows.
    fn union_distinct(&self) -> &'static str;

    /// The quoted name of the synthesized column `name` (E6-4.12), as the dialect spells the
    /// names it adds.
    fn synthesized_column(&self, name: &str) -> String;

    /// Whether the dialect joins on any condition. A dialect that does not joins only on
    /// equalities (E6-7): a condition that is not one is a filter after a cross join.
    fn joins_on_any_condition(&self) -> bool;

    /// Whether the dialect keeps the qualified names of the columns read through
    /// `alias.*`; a dialect that does not has each column named.
    fn keeps_names_through_star(&self) -> bool;

    /// Whether each branch of a union casts its values to the result types, for a dialect
    /// that would otherwise give the union a common type of its own.
    fn casts_union_branches(&self) -> bool;
}

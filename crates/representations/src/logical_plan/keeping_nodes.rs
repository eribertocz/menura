//! The constructors of the nodes that output the columns of their input unchanged (E4-3):
//! each takes its input's schema, shared, so none can be built with another.

use menura_model::expression::Expression;

use super::PlanNode;
use super::items::SortItem;
use super::operation::Operation;
use super::policy_nodes::{RowPolicyOperation, SemiJoinOperation};
use super::shift::ShiftedRange;
use crate::names::ColumnName;
use crate::non_empty::NonEmpty;
use crate::origin::Origin;

impl PlanNode {
    /// `Filter(input, predicate)` (E4-3.3): the rows of `input` where `predicate` is TRUE.
    #[must_use]
    pub fn filter(input: PlanNode, predicate: Expression, origin: Origin) -> Self {
        let schema = input.schema.clone();
        let operation = Operation::Filter {
            input: Box::new(input),
            predicate,
        };
        Self {
            operation,
            schema,
            origin,
        }
    }

    /// The `ShiftedFilter` of `input` (E4-4.0d, E4-8.4): the rows where `predicate`, when
    /// given, and the shifted `range` are TRUE.
    #[must_use]
    pub fn shifted_filter(
        input: PlanNode,
        predicate: Option<Expression>,
        range: ShiftedRange,
        origin: Origin,
    ) -> Self {
        let schema = input.schema.clone();
        let operation = Operation::ShiftedFilter {
            input: Box::new(input),
            predicate,
            range,
        };
        Self {
            operation,
            schema,
            origin,
        }
    }

    /// The `SemiJoin` node of `semi_join` (E4-3.4, E4-6.11).
    #[must_use]
    pub fn semi_join(semi_join: SemiJoinOperation, origin: Origin) -> Self {
        Self {
            schema: semi_join.input().schema.clone(),
            operation: Operation::SemiJoin(semi_join),
            origin,
        }
    }

    /// The `RowPolicy` node of `row_policy` (E4-3.17, E4-6.11).
    #[must_use]
    pub fn row_policy(row_policy: RowPolicyOperation, origin: Origin) -> Self {
        Self {
            schema: row_policy.input().schema.clone(),
            operation: Operation::RowPolicy(row_policy),
            origin,
        }
    }

    /// `Deduplicate(input, group, identity)` (E4-3.5): one row of `input` per (`group` values,
    /// `identity`) pair.
    #[must_use]
    pub fn deduplicate(
        input: PlanNode,
        group: Vec<Expression>,
        identity: NonEmpty<ColumnName>,
        origin: Origin,
    ) -> Self {
        let schema = input.schema.clone();
        let operation = Operation::Deduplicate {
            input: Box::new(input),
            group,
            identity,
        };
        Self {
            operation,
            schema,
            origin,
        }
    }

    /// `PeriodRange(input, coverage)` (CHK-7.4): the rows of `input` whose `coverage` day lies
    /// in the bound periods.
    #[must_use]
    pub fn period_range(input: PlanNode, coverage: ColumnName, origin: Origin) -> Self {
        let schema = input.schema.clone();
        let operation = Operation::PeriodRange {
            input: Box::new(input),
            coverage,
        };
        Self {
            operation,
            schema,
            origin,
        }
    }

    /// `Distinct(input)` (E4-3.20): one row of each set of equal rows of `input`.
    #[must_use]
    pub fn distinct(input: PlanNode, origin: Origin) -> Self {
        let schema = input.schema.clone();
        let operation = Operation::Distinct {
            input: Box::new(input),
        };
        Self {
            operation,
            schema,
            origin,
        }
    }

    /// `Sort(input, items)`: the rows of `input` ordered by `items`.
    #[must_use]
    pub fn sort(input: PlanNode, items: Vec<SortItem>, origin: Origin) -> Self {
        let schema = input.schema.clone();
        let operation = Operation::Sort {
            input: Box::new(input),
            items,
        };
        Self {
            operation,
            schema,
            origin,
        }
    }

    /// `Limit(input, rows)`: at most `rows` rows of `input`.
    #[must_use]
    pub fn limit(input: PlanNode, rows: u64, origin: Origin) -> Self {
        let schema = input.schema.clone();
        let operation = Operation::Limit {
            input: Box::new(input),
            rows,
        };
        Self {
            operation,
            schema,
            origin,
        }
    }
}

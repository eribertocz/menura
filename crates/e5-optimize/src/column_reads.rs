//! The plan columns that expressions and plan nodes read.

use std::collections::BTreeSet;

use menura_model::expression::{AggregateCall, Expression};
use menura_representations::logical_plan::{
    AggregateComponent, JoinCondition, LookupKey, NamedExpression, Operation, PlanNode, RankColumn,
    TemporalCoverage, WindowFunctionColumn,
};
use menura_representations::names::ColumnName;

/// The names of plan columns, as text.
pub(crate) type ColumnNames = BTreeSet<String>;

/// Adds the columns that `operation` itself reads, not its inputs, to `columns`: the
/// expressions, conditions (the `from_time` of a temporal coverage condition included,
/// E5-3.1a), keys, identities and sort columns it carries. A `Snapshot` and a
/// `Population` read their own rules, which this does not cover.
pub(crate) fn add_operation_reads(operation: &Operation, columns: &mut ColumnNames) {
    match operation {
        Operation::Join { .. }
        | Operation::FullJoin { .. }
        | Operation::SemiJoin(_)
        | Operation::RowPolicy(_) => add_condition_reads(operation, columns),
        Operation::RelationJoin { condition, .. } => {
            if let Some(condition) = condition {
                add_expression_reads(condition, columns);
            }
        }
        Operation::Filter { .. } | Operation::ShiftedFilter { .. } => {
            add_filter_reads(operation, columns);
        }
        Operation::PeriodRange { .. } | Operation::ToDate { .. } | Operation::Window { .. } => {
            columns.extend(time_column(operation));
        }
        Operation::Deduplicate {
            group, identity, ..
        } => add_deduplicate_reads(group, identity, columns),
        Operation::Aggregate {
            keys, components, ..
        } => add_aggregate_reads(keys, components, columns),
        Operation::Stitch { keys, .. } => {
            columns.extend(keys.iter().map(|key| key.as_str().to_owned()));
        }
        Operation::Lookup { mapping, .. } => {
            columns.extend(mapping.iter().map(|key| match key {
                LookupKey::Equal { result, .. } => result.as_str().to_owned(),
            }));
        }
        Operation::Project { expressions, .. } => expressions
            .iter()
            .for_each(|named| add_expression_reads(&named.expression, columns)),
        Operation::Sort { items, .. } => {
            columns.extend(items.iter().map(|item| item.column.as_str().to_owned()));
        }
        Operation::Rank { rankings, .. } => add_rank_reads(rankings, columns),
        Operation::WindowFunctions { functions, .. } => {
            add_window_function_reads(functions, columns);
        }
        Operation::Distinct { input } => add_every_column(input, columns),
        Operation::Scan { .. }
        | Operation::Population { .. }
        | Operation::Periods { .. }
        | Operation::Snapshot { .. }
        | Operation::Concatenate { .. }
        | Operation::SetOperation { .. }
        | Operation::Limit { .. } => {}
    }
}

/// Adds every column of `input`, which a `Distinct` over it compares (SQN-5.4).
fn add_every_column(input: &PlanNode, columns: &mut ColumnNames) {
    columns.extend(
        input
            .schema()
            .columns()
            .iter()
            .map(|column| column.name.as_str().to_owned()),
    );
}

/// Adds the columns an `Aggregate` reads: those of its keys and of its components.
fn add_aggregate_reads(
    keys: &[NamedExpression],
    components: &[AggregateComponent],
    columns: &mut ColumnNames,
) {
    for key in keys {
        add_expression_reads(&key.expression, columns);
    }
    for component in components {
        add_component_reads(component, columns);
    }
}

/// Adds the columns the condition of a `Join`, `FullJoin` or row-policy node (E4-6.11) reads:
/// its keys and coverage condition, or the predicate of a `RowPolicy`.
fn add_condition_reads(operation: &Operation, columns: &mut ColumnNames) {
    match operation {
        Operation::Join { on, temporal, .. } => add_join_reads(on, temporal.as_ref(), columns),
        Operation::FullJoin { on, .. } => add_join_reads(on, None, columns),
        Operation::SemiJoin(semi_join) => {
            add_join_reads(semi_join.on(), semi_join.temporal(), columns);
        }
        Operation::RowPolicy(row_policy) => add_expression_reads(row_policy.predicate(), columns),
        _ => {}
    }
}

/// Adds the columns the rank columns `rankings` read, their partition and order columns, to
/// `columns`: rank inputs (E5-3.1a, RNK-6.4).
fn add_rank_reads(rankings: &[RankColumn], columns: &mut ColumnNames) {
    for ranking in rankings {
        columns.extend(
            ranking
                .partition_by
                .iter()
                .map(|name| name.as_str().to_owned()),
        );
        columns.extend(
            ranking
                .order_by
                .iter()
                .map(|item| item.column.as_str().to_owned()),
        );
    }
}

/// Adds the columns the window functions `functions` read, their arguments, partition and order
/// columns, to `columns` (SQN-6.6).
fn add_window_function_reads(functions: &[WindowFunctionColumn], columns: &mut ColumnNames) {
    for function in functions {
        for argument in &function.arguments {
            add_expression_reads(argument, columns);
        }
        columns.extend(
            function
                .partition
                .iter()
                .map(|name| name.as_str().to_owned()),
        );
        columns.extend(
            function
                .order
                .iter()
                .map(|item| item.column.as_str().to_owned()),
        );
    }
}

/// The one column a `PeriodRange`, `ToDate` or `Window` reads: its coverage or time value.
fn time_column(operation: &Operation) -> Option<String> {
    match operation {
        Operation::PeriodRange {
            coverage: column, ..
        }
        | Operation::ToDate {
            dimension: column, ..
        }
        | Operation::Window {
            dimension: column, ..
        } => Some(column.as_str().to_owned()),
        _ => None,
    }
}

/// Adds the columns the condition of a join reads on its left side: the left column of each
/// key pair, and the `from_time` of a temporal coverage condition (E5-3.1a, VAL-2.8).
fn add_join_reads(
    on: &[JoinCondition],
    temporal: Option<&TemporalCoverage>,
    columns: &mut ColumnNames,
) {
    columns.extend(on.iter().map(|pair| pair.left.as_str().to_owned()));
    if let Some(coverage) = temporal {
        columns.insert(coverage.from_time.as_str().to_owned());
    }
}

/// Adds the columns a `Filter` or a `ShiftedFilter` reads: its predicate, and the column of
/// its shifted range.
fn add_filter_reads(operation: &Operation, columns: &mut ColumnNames) {
    match operation {
        Operation::Filter { predicate, .. } => add_expression_reads(predicate, columns),
        Operation::ShiftedFilter {
            predicate, range, ..
        } => {
            if let Some(predicate) = predicate {
                add_expression_reads(predicate, columns);
            }
            add_expression_reads(&range.column, columns);
        }
        _ => {}
    }
}

/// Adds the columns a `Deduplicate` reads, its `group` and its `identity`, to `columns`.
fn add_deduplicate_reads(group: &[Expression], identity: &[ColumnName], columns: &mut ColumnNames) {
    for expression in group {
        add_expression_reads(expression, columns);
    }
    columns.extend(identity.iter().map(|name| name.as_str().to_owned()));
}

/// Adds the columns `component` reads, in its call and its filter, to `columns`.
fn add_component_reads(component: &AggregateComponent, columns: &mut ColumnNames) {
    add_call_reads(&component.call, columns);
    if let Some(filter) = &component.filter {
        add_expression_reads(filter, columns);
    }
}

/// Adds the columns `call` reads to `columns`.
fn add_call_reads(call: &AggregateCall, columns: &mut ColumnNames) {
    match call {
        AggregateCall::CountRows => {}
        AggregateCall::Simple { argument, .. } | AggregateCall::Distinct { argument, .. } => {
            add_expression_reads(argument, columns);
        }
        AggregateCall::Percentile {
            fraction, ordering, ..
        } => {
            add_expression_reads(fraction, columns);
            add_expression_reads(ordering, columns);
        }
    }
}

/// Adds the name of every column `expression` references to `columns`. Plan expressions
/// reference columns by unqualified name (E4-3.11); a qualified reference adds its name too.
pub(crate) fn add_expression_reads(expression: &Expression, columns: &mut ColumnNames) {
    for operand in operands(expression) {
        add_expression_reads(operand, columns);
    }
    match expression {
        Expression::Reference(reference) | Expression::MetricAggregate(reference) => {
            columns.insert(reference.name.text().to_owned());
        }
        Expression::Aggregate { call, .. } => add_call_reads(call, columns),
        _ => {}
    }
}

/// The direct sub-expressions of `expression`, in written order, except the arguments of an
/// aggregate call.
fn operands(expression: &Expression) -> Vec<&Expression> {
    match expression {
        Expression::Literal(_)
        | Expression::Reference(_)
        | Expression::MetricAggregate(_)
        | Expression::UserAttribute(_)
        | Expression::CurrentDate
        | Expression::CurrentTime
        | Expression::CurrentTimestamp => Vec::new(),
        Expression::Unary { operand, .. }
        | Expression::IsNull { operand, .. }
        | Expression::Cast { operand, .. }
        | Expression::Extract { operand, .. }
        | Expression::DateTrunc { operand, .. } => vec![operand],
        Expression::Binary { left, right, .. } | Expression::IsDistinctFrom { left, right, .. } => {
            vec![left, right]
        }
        Expression::InList { operand, list, .. } => {
            let mut operands = vec![operand.as_ref()];
            operands.extend(list);
            operands
        }
        Expression::Between {
            operand, low, high, ..
        } => vec![operand, low, high],
        Expression::Like {
            operand, pattern, ..
        } => vec![operand, pattern],
        Expression::Case {
            operand,
            branches,
            otherwise,
        } => {
            let mut operands: Vec<&Expression> = operand.iter().map(AsRef::as_ref).collect();
            for branch in branches {
                operands.push(&branch.condition);
                operands.push(&branch.result);
            }
            operands.extend(otherwise.iter().map(AsRef::as_ref));
            operands
        }
        Expression::DateAdd {
            amount, operand, ..
        } => vec![amount, operand],
        Expression::DateDiff { start, end, .. } => vec![start, end],
        Expression::Function { arguments, .. } => arguments.iter().collect(),
        Expression::Aggregate { filter, .. } => filter.iter().map(AsRef::as_ref).collect(),
    }
}

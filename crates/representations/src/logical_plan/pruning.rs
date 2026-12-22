//! The columns each step of a plan must carry (E6-4.14): the common table expression of a
//! `Join` carries a column of its inputs only while a later `Join` condition, filter,
//! aggregate, row-policy node or output reads it. Both generators read the same answer, so the
//! SQL of a join chain grows linearly with its length (R14).

use std::collections::{BTreeMap, BTreeSet};

use menura_model::expression::{AggregateCall, Expression};

use super::items::{AggregateComponent, JoinCondition, NamedExpression};
use super::shared_steps::SharedSteps;
use super::{Operation, PlanNode, TemporalCoverage};
use crate::names::ColumnName;

/// The names of plan columns.
type Names = BTreeSet<String>;

/// For the nodes whose step may carry fewer columns than their schema, the columns that a later
/// node reads: the `Join` and `RelationJoin` nodes, and the query `Filter`, `ShiftedFilter` and
/// `Deduplicate` nodes between a join and the node that consumes its rows. A node it does not
/// list carries every column of its schema.
///
/// Equal nodes of the join subplan that the branches of a SQL-form query share (SQJ-5.1) carry
/// the columns that all their readers read, so that one step serves every branch (E6-4.12).
#[derive(Debug, Clone, Default)]
pub struct CarriedColumns {
    columns: BTreeMap<usize, Names>,
    classes: SharedSteps,
}

impl CarriedColumns {
    /// The carried columns of every node of the plan rooted at `plan`, whose own columns are
    /// all read. The walk goes from the root down, readers before inputs, and walks a node
    /// again only when a reader adds columns to those it carries; the columns of a node only
    /// grow, up to its schema, so a node shared by several readers (E4-6.5c) is walked a
    /// bounded number of times.
    #[must_use]
    pub fn of(plan: &PlanNode) -> Self {
        let classes = SharedSteps::of(plan);
        let mut reads: BTreeMap<usize, Option<Names>> = BTreeMap::new();
        let mut pending: Vec<(&PlanNode, Option<Names>)> = vec![(plan, None)];
        while let Some((node, read)) = pending.pop() {
            // Only the columns of its schema can be read from a node: keeping only them bounds
            // each set by the width of its node, so that the walk stays linear in the length
            // of a join chain.
            let read = read.map(|read| outputs(node, &read));
            let class = classes.class(node);
            let read = match reads.get(&class) {
                None => read,
                Some(known) => match widened(known.as_ref(), read) {
                    Widening::Wider(widened) => widened,
                    Widening::Unchanged => continue,
                },
            };
            for (input, input_read) in input_reads(node, read.as_ref()).into_iter().rev() {
                pending.push((input, input_read));
            }
            reads.insert(class, read);
        }
        let columns = reads
            .into_iter()
            .filter_map(|(class, read)| read.map(|read| (class, read)))
            .collect();
        Self { columns, classes }
    }

    /// Whether the step of `node` carries its column `name`: always, unless the walk found the
    /// columns read after `node` and `name` is not one of them.
    #[must_use]
    pub fn carries(&self, node: &PlanNode, name: &ColumnName) -> bool {
        self.columns
            .get(&self.classes.class(node))
            .is_none_or(|read| read.contains(name.as_str()))
    }

    /// Whether the steps of `first` and `second` carry the same columns, so that one step can
    /// serve both (E6-4.12: a node already emitted is not emitted again).
    #[must_use]
    pub fn same(&self, first: &PlanNode, second: &PlanNode) -> bool {
        self.columns.get(&self.classes.class(first))
            == self.columns.get(&self.classes.class(second))
    }
}

/// What another reader of a node adds to the columns read after it.
enum Widening {
    /// The reader reads no column that is not read already.
    Unchanged,
    /// The columns read after the node with the reader's (`None`, every column).
    Wider(Option<Names>),
}

/// The columns `known`, read after a node (`None`, every column), widened by `read`, which
/// another reader reads after it.
fn widened(known: Option<&Names>, read: Option<Names>) -> Widening {
    match (known, read) {
        (None, _) => Widening::Unchanged,
        (Some(_), None) => Widening::Wider(None),
        (Some(known), Some(read)) => {
            if read.is_subset(known) {
                Widening::Unchanged
            } else {
                Widening::Wider(Some(known.union(&read).cloned().collect()))
            }
        }
    }
}

/// The columns of `read` that `node` outputs.
fn outputs(node: &PlanNode, read: &Names) -> Names {
    node.schema()
        .columns()
        .iter()
        .map(|column| column.name.as_str())
        .filter(|name| read.contains(*name))
        .map(str::to_owned)
        .collect()
}

/// Each input of `node` with the columns read after it, when they are known: `read`, the
/// columns read after `node` (`None` when every one is), with the columns `node` itself reads.
fn input_reads<'plan>(
    node: &'plan PlanNode,
    read: Option<&Names>,
) -> Vec<(&'plan PlanNode, Option<Names>)> {
    let kept = |own: Names| read.map(|read| read.union(&own).cloned().collect::<Names>());
    match node.operation() {
        Operation::Aggregate {
            input,
            keys,
            components,
        } => vec![(input.as_ref(), aggregate_reads(keys, components))],
        Operation::Filter { input, predicate } => {
            vec![(input.as_ref(), kept(expression_reads(predicate)))]
        }
        Operation::ShiftedFilter {
            input,
            predicate,
            range,
        } => {
            let mut own = expression_reads(&range.column);
            own.extend(predicate.iter().flat_map(expression_reads));
            vec![(input.as_ref(), kept(own))]
        }
        Operation::Deduplicate {
            input,
            group,
            identity,
        } => vec![(input.as_ref(), kept(deduplicate_reads(group, identity)))],
        Operation::Join { .. } | Operation::RelationJoin { .. } => join_input_reads(node, read),
        _ => node
            .inputs()
            .into_iter()
            .map(|input| (input, None))
            .collect(),
    }
}

/// Each input of the `Join` or `RelationJoin` `node` with the columns read after it, as
/// [`input_reads`] states: those read after `node`, `read`, with those of its condition.
fn join_input_reads<'plan>(
    node: &'plan PlanNode,
    read: Option<&Names>,
) -> Vec<(&'plan PlanNode, Option<Names>)> {
    let kept = |own: Names| read.map(|read| read.union(&own).cloned().collect::<Names>());
    match node.operation() {
        Operation::Join {
            left,
            right,
            on,
            temporal,
            ..
        } => {
            // Along a temporal relationship, a generator may number and rank the rows of the
            // left input with all its columns (VAL-2.8), so the left input carries them all.
            let read = kept(join_reads(on, temporal.as_ref()));
            let left_read = read.clone().filter(|_| temporal.is_none());
            vec![(left.as_ref(), left_read), (right.as_ref(), read)]
        }
        Operation::RelationJoin {
            left,
            right,
            condition,
            ..
        } => {
            let read = kept(condition.as_ref().map(expression_reads).unwrap_or_default());
            vec![(left.as_ref(), read.clone()), (right.as_ref(), read)]
        }
        _ => node
            .inputs()
            .into_iter()
            .map(|input| (input, None))
            .collect(),
    }
}

/// The columns a `Deduplicate` reads: its identity and its group.
fn deduplicate_reads(group: &[Expression], identity: &[ColumnName]) -> Names {
    let mut read: Names = identity
        .iter()
        .map(|name| name.as_str().to_owned())
        .collect();
    for expression in group {
        read.extend(expression_reads(expression));
    }
    read
}

/// The columns an `Aggregate` reads: its keys and components; `None`, every column, when a
/// component is recomposed from a summary (E6-4.15).
fn aggregate_reads(keys: &[NamedExpression], components: &[AggregateComponent]) -> Option<Names> {
    let mut read = Names::new();
    for key in keys {
        read.extend(expression_reads(&key.expression));
    }
    for component in components {
        if component.recomposition.is_some() {
            return None;
        }
        add_call_reads(&component.call, &mut read);
        if let Some(filter) = &component.filter {
            read.extend(expression_reads(filter));
        }
    }
    Some(read)
}

/// The columns a join condition reads, on both sides: its key pairs and, along a temporal
/// relationship, its coverage condition.
fn join_reads(on: &[JoinCondition], temporal: Option<&TemporalCoverage>) -> Names {
    let mut read = Names::new();
    for pair in on {
        read.insert(pair.left.as_str().to_owned());
        read.insert(pair.right.as_str().to_owned());
    }
    if let Some(coverage) = temporal {
        read.insert(coverage.from_time.as_str().to_owned());
        read.insert(coverage.range.valid_from.as_str().to_owned());
        read.insert(coverage.range.valid_to.as_str().to_owned());
    }
    read
}

/// The name of every column `expression` references.
fn expression_reads(expression: &Expression) -> Names {
    let mut read = Names::new();
    add_expression_reads(expression, &mut read);
    read
}

fn add_expression_reads(expression: &Expression, read: &mut Names) {
    for operand in operands(expression) {
        add_expression_reads(operand, read);
    }
    match expression {
        Expression::Reference(reference) | Expression::MetricAggregate(reference) => {
            read.insert(reference.name.text().to_owned());
        }
        Expression::Aggregate { call, .. } => add_call_reads(call, read),
        _ => {}
    }
}

fn add_call_reads(call: &AggregateCall, read: &mut Names) {
    match call {
        AggregateCall::CountRows => {}
        AggregateCall::Simple { argument, .. } | AggregateCall::Distinct { argument, .. } => {
            add_expression_reads(argument, read);
        }
        AggregateCall::Percentile {
            fraction, ordering, ..
        } => {
            add_expression_reads(fraction, read);
            add_expression_reads(ordering, read);
        }
    }
}

/// The direct sub-expressions of `expression`, except the arguments of an aggregate call.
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

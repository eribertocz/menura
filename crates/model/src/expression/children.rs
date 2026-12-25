//! The direct subexpressions of an expression tree node, in written order.
//!
//! This is the one place that lists, for each variant, which of its fields are
//! subexpressions: a new variant of [`Expression`] or [`AggregateCall`] is added here and
//! every walk over expression trees follows it.

use super::call::AggregateCall;
use super::tree::Expression;

impl Expression {
    /// The direct subexpressions of this node, in the order they are written; for an
    /// aggregate, its arguments and then its `FILTER (WHERE …)` condition. A leaf has none.
    ///
    /// ```
    /// use menura_model::expression::{BinaryOperator, Expression, Literal};
    ///
    /// let one = Expression::Literal(Literal::Boolean(true));
    /// let two = Expression::Literal(Literal::Null);
    /// let sum = Expression::Binary {
    ///     operator: BinaryOperator::Add,
    ///     left: Box::new(one.clone()),
    ///     right: Box::new(two.clone()),
    /// };
    /// assert_eq!(sum.children(), [&one, &two]);
    /// assert!(one.children().is_empty());
    /// ```
    #[must_use]
    pub fn children(&self) -> Vec<&Expression> {
        match self {
            Expression::Aggregate { call, filter } => call
                .arguments()
                .into_iter()
                .chain(filter.as_deref())
                .collect(),
            _ => self.children_outside_aggregates(),
        }
    }

    /// The direct subexpressions of this node, in written order, except the arguments of an
    /// aggregate call: for an aggregate, only its `FILTER (WHERE …)` condition. Otherwise
    /// the same as [`Expression::children`].
    #[must_use]
    pub fn children_outside_aggregates(&self) -> Vec<&Expression> {
        match self {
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
            Expression::Binary { left, right, .. }
            | Expression::IsDistinctFrom { left, right, .. } => vec![left, right],
            Expression::InList { operand, list, .. } => {
                std::iter::once(operand.as_ref()).chain(list).collect()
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
            } => operand
                .as_deref()
                .into_iter()
                .chain(
                    branches
                        .iter()
                        .flat_map(|branch| [&branch.condition, &branch.result]),
                )
                .chain(otherwise.as_deref())
                .collect(),
            Expression::DateAdd {
                amount, operand, ..
            } => vec![amount, operand],
            Expression::DateDiff { start, end, .. } => vec![start, end],
            Expression::Function { arguments, .. } => arguments.iter().collect(),
            Expression::Aggregate { filter, .. } => filter.as_deref().into_iter().collect(),
        }
    }

    /// The direct subexpressions of this node, mutably, in the order of
    /// [`Expression::children`].
    pub fn children_mut(&mut self) -> Vec<&mut Expression> {
        match self {
            Expression::Aggregate { call, filter } => call
                .arguments_mut()
                .into_iter()
                .chain(filter.as_deref_mut())
                .collect(),
            _ => self.children_outside_aggregates_mut(),
        }
    }

    /// The direct subexpressions of this node, mutably, in the order of
    /// [`Expression::children_outside_aggregates`].
    fn children_outside_aggregates_mut(&mut self) -> Vec<&mut Expression> {
        match self {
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
            | Expression::DateTrunc { operand, .. } => vec![operand.as_mut()],
            Expression::Binary { left, right, .. }
            | Expression::IsDistinctFrom { left, right, .. } => {
                vec![left.as_mut(), right.as_mut()]
            }
            Expression::InList { operand, list, .. } => std::iter::once(operand.as_mut())
                .chain(list.iter_mut())
                .collect(),
            Expression::Between {
                operand, low, high, ..
            } => vec![operand.as_mut(), low.as_mut(), high.as_mut()],
            Expression::Like {
                operand, pattern, ..
            } => vec![operand.as_mut(), pattern.as_mut()],
            Expression::Case {
                operand,
                branches,
                otherwise,
            } => operand
                .as_deref_mut()
                .into_iter()
                .chain(
                    branches
                        .iter_mut()
                        .flat_map(|branch| [&mut branch.condition, &mut branch.result]),
                )
                .chain(otherwise.as_deref_mut())
                .collect(),
            Expression::DateAdd {
                amount, operand, ..
            } => vec![amount.as_mut(), operand.as_mut()],
            Expression::DateDiff { start, end, .. } => vec![start.as_mut(), end.as_mut()],
            Expression::Function { arguments, .. } => arguments.iter_mut().collect(),
            Expression::Aggregate { filter, .. } => filter.as_deref_mut().into_iter().collect(),
        }
    }
}

impl AggregateCall {
    /// The arguments of this call, in written order: none for `COUNT(*)`.
    #[must_use]
    pub fn arguments(&self) -> Vec<&Expression> {
        match self {
            AggregateCall::CountRows => Vec::new(),
            AggregateCall::Simple { argument, .. } | AggregateCall::Distinct { argument, .. } => {
                vec![argument]
            }
            AggregateCall::Percentile {
                fraction, ordering, ..
            } => vec![fraction, ordering],
        }
    }

    /// The arguments of this call, mutably, in the order of [`AggregateCall::arguments`].
    pub fn arguments_mut(&mut self) -> Vec<&mut Expression> {
        match self {
            AggregateCall::CountRows => Vec::new(),
            AggregateCall::Simple { argument, .. } | AggregateCall::Distinct { argument, .. } => {
                vec![argument.as_mut()]
            }
            AggregateCall::Percentile {
                fraction, ordering, ..
            } => vec![fraction.as_mut(), ordering.as_mut()],
        }
    }
}

#[cfg(test)]
mod tests;

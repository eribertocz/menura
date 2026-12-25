//! What an expression of the statement contains: field references, `AGG(…)` terms, and the
//! constructs the SQL form does not accept (E1-4 "SELECT items", "WHERE", E1-4.8).

use menura_model::expression::{AggregateCall, Expression, Reference};

/// The kinds of term an expression contains, outside and inside its `AGG(…)` terms.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct Contents {
    /// A field reference outside every `AGG(…)` term.
    pub(super) field_reference: bool,
    /// The aggregated terms.
    pub(super) aggregated: AggregatedTerms,
    /// A reference that stands for a scalar subquery (SQN-2.5).
    pub(super) subquery: bool,
    /// The first construct the SQL form does not accept: `USER_ATTRIBUTE`, or `AGG(…)`, an
    /// aggregate or a scalar subquery inside an ordinary aggregate (SQN-4.1).
    pub(super) unsupported: Option<&'static str>,
}

/// The aggregated terms an expression contains.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(super) struct AggregatedTerms {
    /// An `AGG(…)` or `MEASURE(…)` term.
    pub(super) metric: bool,
    /// An ordinary aggregate function such as `SUM` (SQN-4.1); the field references of its
    /// arguments are not field references outside an aggregate.
    pub(super) raw: bool,
}

impl Contents {
    /// Whether the expression has an aggregated term: `AGG(…)`, `MEASURE(…)` or an ordinary
    /// aggregate (SQN-1.3).
    pub(super) fn aggregates(&self) -> bool {
        self.aggregated.metric || self.aggregated.raw
    }
}

/// The contents of `expression`.
pub(super) fn contents(expression: &Expression) -> Contents {
    contents_reading(expression, None)
}

/// The contents of `expression`, in which a reference qualified by the delimited identifier
/// `subqueries` stands for a scalar subquery (SQN-2.5).
pub(super) fn contents_reading(expression: &Expression, subqueries: Option<&str>) -> Contents {
    let mut found = Contents::default();
    let mut pending = vec![expression];
    while let Some(expression) = pending.pop() {
        match expression {
            Expression::Reference(reference) if is_subquery(reference, subqueries) => {
                found.subquery = true;
            }
            Expression::Reference(_) => found.field_reference = true,
            Expression::MetricAggregate(_) => found.aggregated.metric = true,
            Expression::Aggregate { .. } => {
                found.aggregated.raw = true;
                for part in children(expression) {
                    let inner = contents_reading(part, subqueries);
                    let construct = if inner.aggregated.metric {
                        Some("AGG(…) inside an ordinary aggregate")
                    } else if inner.aggregated.raw {
                        Some("an aggregate function inside an ordinary aggregate")
                    } else if inner.subquery {
                        Some("a scalar subquery inside an ordinary aggregate")
                    } else {
                        inner.unsupported
                    };
                    if let Some(construct) = construct {
                        found.unsupported.get_or_insert(construct);
                    }
                }
                continue;
            }
            Expression::UserAttribute(_) => {
                found.unsupported.get_or_insert("USER_ATTRIBUTE");
            }
            _ => {}
        }
        pending.extend(children(expression));
    }
    found
}

/// Whether `reference` is qualified by the delimited identifier `subqueries`: it stands for a
/// scalar subquery (SQN-2.5).
pub(super) fn is_subquery(reference: &Reference, subqueries: Option<&str>) -> bool {
    match (&reference.qualifier, subqueries) {
        (Some(qualifier), Some(subqueries)) => {
            qualifier.is_delimited() && qualifier.text() == subqueries
        }
        _ => false,
    }
}

/// Every field reference and `AGG(…)` argument of `expression`, in written order.
pub(super) fn references(expression: &Expression) -> Vec<&Reference> {
    let mut found = Vec::new();
    let mut pending = vec![expression];
    while let Some(expression) = pending.pop() {
        if let Expression::Reference(reference) | Expression::MetricAggregate(reference) =
            expression
        {
            found.push(reference);
        }
        let mut next = children(expression);
        next.reverse();
        pending.extend(next);
    }
    found
}

/// The direct subexpressions of `expression`.
pub(super) fn children(expression: &Expression) -> Vec<&Expression> {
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
        Expression::Aggregate { call, filter } => aggregate_children(call)
            .into_iter()
            .chain(filter.as_deref())
            .collect(),
    }
}

fn aggregate_children(call: &AggregateCall) -> Vec<&Expression> {
    match call {
        AggregateCall::CountRows => Vec::new(),
        AggregateCall::Simple { argument, .. } | AggregateCall::Distinct { argument, .. } => {
            vec![argument]
        }
        AggregateCall::Percentile {
            fraction, ordering, ..
        } => vec![fraction, ordering],
    }
}

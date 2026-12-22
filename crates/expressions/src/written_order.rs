//! The literals of an expression tree that a typing problem can be located at, in written
//! order.

use menura_model::expression::{AggregateCall, Expression, Literal, ScalarFunction};

/// The literals of `expression` that a typing problem can be located at, in written order: the
/// order in which they appear in the text the tree was parsed from. They are the number
/// literals (integer, decimal and float, E0F-3.1) and the text literal that is the pattern of
/// a `REGEXP_LIKE` call (E0F-12.4).
///
/// ```
/// use menura_expressions::{located_literals, parse};
/// let tree = parse("CASE WHEN a > 1 THEN 2.5 ELSE CAST(b AS DECIMAL(10, 2)) END").unwrap();
/// assert_eq!(located_literals(&tree).len(), 2);
/// let tree = parse("REGEXP_LIKE(s, '^a') AND s <> 'b' AND n > 1").unwrap();
/// assert_eq!(located_literals(&tree).len(), 2);
/// ```
#[must_use]
pub fn located_literals(expression: &Expression) -> Vec<&Expression> {
    let mut found = Vec::new();
    let mut patterns = Vec::new();
    let mut pending = vec![expression];
    while let Some(node) = pending.pop() {
        let located = match node {
            Expression::Literal(Literal::Integer(_) | Literal::Decimal(_) | Literal::Float(_)) => {
                true
            }
            Expression::Literal(Literal::Text(_)) => patterns.contains(&address(node)),
            _ => false,
        };
        if located {
            found.push(node);
        }
        if let Some(pattern) = regexp_pattern(node) {
            patterns.push(address(pattern));
        }
        let mut next = children(node);
        next.reverse();
        pending.extend(next);
    }
    found
}

/// The pattern of `expression` when it is a `REGEXP_LIKE` call whose pattern is a text
/// literal.
fn regexp_pattern(expression: &Expression) -> Option<&Expression> {
    match expression {
        Expression::Function {
            function: ScalarFunction::RegexpLike,
            arguments,
        } => arguments
            .get(1)
            .filter(|pattern| matches!(pattern, Expression::Literal(Literal::Text(_)))),
        _ => None,
    }
}

/// The address of `node`, which identifies it in the tree.
fn address(node: &Expression) -> usize {
    std::ptr::from_ref(node).addr()
}

/// The direct subexpressions of `expression`, in written order.
fn children(expression: &Expression) -> Vec<&Expression> {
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

/// The subexpressions of an aggregate call, in written order.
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

//! The literals of an expression tree that a typing problem can be located at, in written
//! order.

use menura_model::expression::{Expression, Literal, ScalarFunction};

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
        let mut next = node.children();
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

//! Every subexpression of an expression, the expression itself first.

use menura_model::expression::Expression;

/// `expression` and each of its subexpressions, depth first, each before its operands.
#[must_use]
pub fn subexpressions(expression: &Expression) -> Vec<&Expression> {
    let mut found = vec![expression];
    let mut index = 0;
    while let Some(current) = found.get(index).copied() {
        found.extend(current.children());
        index = index.saturating_add(1);
    }
    found
}

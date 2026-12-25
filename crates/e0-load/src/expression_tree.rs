//! The one walk over normalized expression trees shared by the substages of E0: every node
//! before its subexpressions, in written order.

use menura_model::expression::Expression;

/// Every node of `expression`, each before its subexpressions, in written order.
pub(crate) fn nodes(expression: &Expression) -> Vec<&Expression> {
    let mut found = Vec::new();
    collect_nodes(expression, &mut found);
    found
}

fn collect_nodes<'tree>(expression: &'tree Expression, found: &mut Vec<&'tree Expression>) {
    found.push(expression);
    for child in expression.children() {
        collect_nodes(child, found);
    }
}

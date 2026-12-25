//! The nodes of an expression tree, in written order, and its references, mutably.

use menura_model::expression::{Expression, Reference};

/// Every node of `expression`, in written order: each node before its subexpressions.
pub(crate) fn nodes(expression: &Expression) -> Vec<&Expression> {
    let mut found = Vec::new();
    let mut pending = vec![expression];
    while let Some(node) = pending.pop() {
        found.push(node);
        let mut next = node.children();
        next.reverse();
        pending.extend(next);
    }
    found
}

/// Calls `visit` on every reference of `expression` and on the metric of every `AGG(…)`, in
/// written order: the order of [`nodes`].
pub(crate) fn for_each_reference_mut(
    expression: &mut Expression,
    visit: &mut impl FnMut(&mut Reference),
) {
    if let Expression::Reference(reference) | Expression::MetricAggregate(reference) = expression {
        visit(reference);
        return;
    }
    for child in expression.children_mut() {
        for_each_reference_mut(child, visit);
    }
}

/// Calls `visit` on every node of `expression`, in written order, each node before its
/// subexpressions; the subexpressions of a node for which `visit` returns `false` are skipped.
pub(crate) fn for_each_node_mut(
    expression: &mut Expression,
    visit: &mut impl FnMut(&mut Expression) -> bool,
) {
    if !visit(expression) {
        return;
    }
    for child in expression.children_mut() {
        for_each_node_mut(child, visit);
    }
}

#[cfg(test)]
mod tests {
    use menura_model::expression::Expression;

    use super::{for_each_node_mut, for_each_reference_mut, nodes};

    const TEXT: &str = "PERCENTILE_CONT(0.5) WITHIN GROUP (ORDER BY -sal) + COUNT(*) \
         + EXTRACT(YEAR FROM hired) + CASE WHEN comm IS NULL THEN 1 END";

    fn written() -> Expression {
        menura_expressions::parse(TEXT).unwrap()
    }

    #[test]
    fn sqn_3_3_the_mutable_walk_visits_the_nodes_in_written_order() {
        let expression = written();
        let expected: Vec<Expression> = nodes(&expression).into_iter().cloned().collect();
        let mut visited = Vec::new();
        let mut copy = written();
        for_each_node_mut(&mut copy, &mut |node| {
            visited.push(node.clone());
            true
        });
        assert_eq!(visited, expected);
        assert!(
            visited
                .iter()
                .any(|node| matches!(node, Expression::Extract { .. }))
        );
        assert!(
            visited
                .iter()
                .any(|node| matches!(node, Expression::Aggregate { .. }))
        );
    }

    #[test]
    fn sqn_3_3_the_mutable_walk_skips_the_subexpressions_it_is_told_to() {
        let mut expression = written();
        let mut visited = 0;
        for_each_node_mut(&mut expression, &mut |_| {
            visited += 1;
            false
        });
        assert_eq!(visited, 1);
    }

    #[test]
    fn sqn_3_3_every_reference_is_visited_in_written_order() {
        let mut expression = written();
        let mut names = Vec::new();
        for_each_reference_mut(&mut expression, &mut |reference| {
            names.push(reference.name.text().to_owned());
        });
        assert_eq!(names, ["sal", "hired", "comm"]);
    }
}

//! The `AGG(…)` terms of a derived formula, in written order (DER-2.1).

use menura_model::expression::{Expression, Reference};

/// The references of the `AGG(…)` terms of `formula`, in written order, each as often as it
/// is written. Aggregate calls are not searched: a derived formula has none (DER-2.3).
pub(crate) fn metric_inputs(formula: &Expression) -> Vec<&Reference> {
    let mut found = Vec::new();
    let mut pending = vec![formula];
    while let Some(expression) = pending.pop() {
        if let Expression::MetricAggregate(reference) = expression {
            found.push(reference);
        }
        if matches!(expression, Expression::Aggregate { .. }) {
            continue;
        }
        let mut children = expression.children();
        children.reverse();
        pending.extend(children);
    }
    found
}

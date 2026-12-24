//! The references of an expression tree, mutably, and the tree that compares a part of an
//! expression with a `SELECT` item (E1-4.11).

use menura_contracts::normalize_unquoted_identifier;
use menura_model::expression::{AggregateCall, Expression, Identifier, Reference};

/// `expression` as E1-4.11 compares it: every regular identifier in upper case, and each
/// qualifier of `qualifiers` removed, as a comparison key writes it.
pub(super) fn normalized(expression: &Expression, qualifiers: &[String]) -> Expression {
    let mut normalized = expression.clone();
    for_each_reference_mut(&mut normalized, &mut |reference| {
        let qualifier = reference.qualifier.take().map(upper);
        reference.qualifier = qualifier.filter(|qualifier| {
            let key = if qualifier.is_delimited() {
                qualifier.text().to_owned()
            } else {
                normalize_unquoted_identifier(qualifier.text())
            };
            !qualifiers.contains(&key)
        });
        reference.name = upper(reference.name.clone());
    });
    normalized
}

/// `identifier` in upper case when it is regular.
fn upper(identifier: Identifier) -> Identifier {
    if identifier.is_delimited() {
        return identifier;
    }
    Identifier::regular(&normalize_unquoted_identifier(identifier.text())).unwrap_or(identifier)
}

/// Calls `visit` on every reference of `expression` and on the metric of every `AGG(…)`, in
/// written order: the order of [`nodes`].
pub(super) fn for_each_reference_mut(
    expression: &mut Expression,
    visit: &mut impl FnMut(&mut Reference),
) {
    if let Expression::Reference(reference) | Expression::MetricAggregate(reference) = expression {
        visit(reference);
        return;
    }
    for child in children_mut(expression) {
        for_each_reference_mut(child, visit);
    }
}

/// The direct subexpressions of `expression`, in written order, mutably: the order of
/// [`children`].
fn children_mut(expression: &mut Expression) -> Vec<&mut Expression> {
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
        | Expression::DateTrunc { operand, .. } => vec![operand.as_mut()],
        Expression::Binary { left, right, .. } | Expression::IsDistinctFrom { left, right, .. } => {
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
        Expression::Aggregate { call, filter } => aggregate_children_mut(call)
            .into_iter()
            .chain(filter.as_deref_mut())
            .collect(),
    }
}

/// The subexpressions of an aggregate call, in written order, mutably.
fn aggregate_children_mut(call: &mut AggregateCall) -> Vec<&mut Expression> {
    match call {
        AggregateCall::CountRows => Vec::new(),
        AggregateCall::Simple { argument, .. } | AggregateCall::Distinct { argument, .. } => {
            vec![argument.as_mut()]
        }
        AggregateCall::Percentile {
            fraction, ordering, ..
        } => vec![fraction.as_mut(), ordering.as_mut()],
    }
}

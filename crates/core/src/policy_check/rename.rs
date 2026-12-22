//! The column references of a row-policy predicate renamed from base fields to summary fields,
//! as E5-3.5a maps them, so that the check of E5-6.1 can compare a summary chain with the chain
//! of the `Scan` it replaced.

use menura_model::expression::{AggregateCall, Expression, Identifier};

/// Renames, in place, every unqualified column reference of `expression` that `rename` maps,
/// to a delimited reference to the new name, the form E5-3.5a writes.
pub(super) fn rename_references(
    expression: &mut Expression,
    rename: &impl Fn(&str) -> Option<String>,
) {
    if let Expression::Reference(reference) = expression {
        if reference.qualifier.is_none()
            && let Some(name) =
                rename(reference.name.text()).and_then(|new| Identifier::delimited(&new))
        {
            reference.name = name;
        }
        return;
    }
    for child in children_mut(expression) {
        rename_references(child, rename);
    }
}

/// The direct subexpressions of `expression`, in the order they are written.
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

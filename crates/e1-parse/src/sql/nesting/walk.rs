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

#[cfg(test)]
mod tests {
    use menura_model::expression::Expression;

    use super::{for_each_reference_mut, normalized};

    /// An expression with every kind of node that has subexpressions.
    const TEXT: &str = "NOT s.a IS NULL OR -b IN (c, d) OR e BETWEEN f AND g OR h LIKE i \
         OR COALESCE(j, k) > PERCENTILE_CONT(0.5) WITHIN GROUP (ORDER BY l) \
         OR COUNT(*) FILTER (WHERE m > 0) > SUM(DISTINCT n) \
         OR DATEDIFF('day', o, p) > 0 OR DATEADD('day', 1, q) > r \
         OR EXTRACT(YEAR FROM s.t) > 0 OR DATE_TRUNC('month', u) > CAST(v AS DATE) \
         OR CASE w WHEN x THEN y ELSE z END > 0";

    fn names(expression: &Expression) -> Vec<String> {
        let mut copy = expression.clone();
        let mut found = Vec::new();
        for_each_reference_mut(&mut copy, &mut |reference| {
            let qualifier = reference
                .qualifier
                .as_ref()
                .map(|qualifier| format!("{}.", qualifier.text()));
            found.push(format!(
                "{}{}",
                qualifier.unwrap_or_default(),
                reference.name.text()
            ));
        });
        found
    }

    #[test]
    fn e1_4_11_every_reference_is_visited_in_written_order() {
        let expression = menura_expressions::parse(TEXT).unwrap();
        let expected: Vec<String> = ["s.a", "b", "c", "d", "e", "f", "g", "h", "i", "j", "k"]
            .into_iter()
            .chain([
                "l", "m", "n", "o", "p", "q", "r", "s.t", "u", "v", "w", "x", "y", "z",
            ])
            .map(str::to_owned)
            .collect();
        assert_eq!(names(&expression), expected);
    }

    #[test]
    fn e1_4_11_the_comparison_tree_is_upper_case_without_the_removed_qualifiers() {
        let expression = menura_expressions::parse(TEXT).unwrap();
        let compared = normalized(&expression, &["S".to_owned()]);
        let found = names(&compared);
        assert_eq!(found.first().map(String::as_str), Some("A"));
        assert!(found.contains(&"T".to_owned()));
        assert!(found.iter().all(|name| name == &name.to_uppercase()));
    }
}

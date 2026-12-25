//! The references an expression makes: the plan columns, catalog columns or fields it names.

use menura_contracts::normalize_unquoted_identifier;
use menura_model::expression::{AggregateCall, Expression, Identifier, Reference};
use menura_model::internal_model::NormalizedName;
use menura_representations::logical_plan::{AggregateComponent, Recomposition};

/// Every reference `expression` makes, `AGG(…)` references included, in written order.
pub(crate) fn references(expression: &Expression) -> Vec<&Reference> {
    let mut found = Vec::new();
    add_references(expression, &mut found);
    found
}

/// The names of the plan columns `component` reads: those of its call, then of its filter,
/// then, for a recomposed average, the summary column of its count (SUM-3.1).
pub(super) fn component_columns(component: &AggregateComponent) -> Vec<&str> {
    let mut found = Vec::new();
    add_call_references(&component.call, &mut found);
    if let Some(filter) = &component.filter {
        add_references(filter, &mut found);
    }
    let mut columns: Vec<&str> = found
        .into_iter()
        .map(|reference| reference.name.text())
        .collect();
    if let Some(Recomposition::Average { count }) = &component.recomposition {
        columns.push(count.as_str());
    }
    columns
}

/// The names of the plan columns `expression` reads: plan expressions reference columns by
/// unqualified name (E4-3.11).
pub(super) fn columns_read(expression: &Expression) -> Vec<&str> {
    references(expression)
        .into_iter()
        .map(|reference| reference.name.text())
        .collect()
}

/// The column and field references `expression` makes anywhere, `AGG(…)` references
/// excluded, in written order.
pub(crate) fn plain_references(expression: &Expression) -> Vec<&Reference> {
    let mut found = Vec::new();
    visit(expression, &mut |current| {
        if let Expression::Reference(reference) = current {
            found.push(reference);
        }
    });
    found
}

/// The references `AGG(…)` makes anywhere in `expression`, in written order.
pub(crate) fn aggregated_references(expression: &Expression) -> Vec<&Reference> {
    let mut found = Vec::new();
    visit(expression, &mut |current| {
        if let Expression::MetricAggregate(reference) = current {
            found.push(reference);
        }
    });
    found
}

fn add_references<'expression>(
    expression: &'expression Expression,
    found: &mut Vec<&'expression Reference>,
) {
    visit(expression, &mut |current| {
        if let Expression::Reference(reference) | Expression::MetricAggregate(reference) = current {
            found.push(reference);
        }
    });
}

fn add_call_references<'call>(call: &'call AggregateCall, found: &mut Vec<&'call Reference>) {
    for argument in call.arguments() {
        add_references(argument, found);
    }
}

/// Calls `action` on `expression` and on every expression inside it, aggregate arguments
/// included, in written order.
fn visit<'expression>(
    expression: &'expression Expression,
    action: &mut impl FnMut(&'expression Expression),
) {
    action(expression);
    for child in expression.children() {
        visit(child, action);
    }
}

/// The normalized name of `identifier` (E0D-1.1): a regular identifier in upper case, a
/// delimited one as written.
pub(crate) fn normalized_name(identifier: &Identifier) -> NormalizedName {
    if identifier.is_delimited() {
        NormalizedName::new(identifier.text())
    } else {
        NormalizedName::new(&normalize_unquoted_identifier(identifier.text()))
    }
}

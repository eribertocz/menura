//! The aggregated terms of a block with ordinary aggregates and their replacement: the
//! `GROUP BY` entries, the ordinary aggregates and the `AGG(…)` terms its items, `HAVING` and
//! hidden `ORDER BY` terms read (SQN-4.1, SQN-4.2).

use menura_contracts::normalize_unquoted_identifier;
use menura_model::expression::{Expression, Identifier, Reference};
use menura_representations::columns::OutputColumn;
use menura_representations::origin::QueryLocation;
use menura_representations::query_tree::{
    QueryDimension, QueryDimensionKind, QueryMetric, QueryMetricKind, QueryTree,
};

use crate::nesting::block::{expression_reference, query_reference};
use crate::walk::{for_each_node_mut, for_each_reference_mut, nodes};

/// The aggregated terms of a block, each distinct term once, in written order.
#[derive(Debug, Default)]
pub(super) struct Terms {
    /// Its ordinary aggregates.
    pub(super) raw: Vec<Expression>,
    /// Where the item, `HAVING` or `ORDER BY` term that holds each of `raw` first is written.
    pub(super) raw_origins: Vec<QueryLocation>,
    /// Its `AGG(…)` terms.
    pub(super) measured: Vec<Expression>,
}

impl Terms {
    /// The terms of the metric items, `HAVING` and hidden `ORDER BY` terms of `tree`.
    pub(super) fn of(tree: &QueryTree) -> Self {
        let mut terms = Self::default();
        for (expression, origin) in aggregated_expressions(tree) {
            for node in nodes(&expression) {
                let list = match node {
                    Expression::Aggregate { .. } => &mut terms.raw,
                    Expression::MetricAggregate(_) => &mut terms.measured,
                    _ => continue,
                };
                if !list.iter().any(|known| same(known, node)) {
                    list.push(node.clone());
                    if matches!(node, Expression::Aggregate { .. }) {
                        terms.raw_origins.push(origin.clone());
                    }
                }
            }
        }
        terms
    }
}

/// The expressions of `tree` that may hold aggregated terms, each with where it is written:
/// its metric items, its `HAVING` and its hidden `ORDER BY` terms, in that order.
fn aggregated_expressions(tree: &QueryTree) -> Vec<(Expression, &QueryLocation)> {
    let nesting = tree.nesting();
    let metrics = tree.columns().iter().filter_map(|column| match column {
        OutputColumn::Metric(metric) => located(metric),
        OutputColumn::Dimension(_) => None,
    });
    let having = nesting
        .and_then(|nesting| nesting.having.as_ref())
        .map(|having| (having.expression.clone(), &having.origin));
    let hidden = nesting
        .into_iter()
        .flat_map(|nesting| &nesting.hidden_metrics)
        .filter_map(located);
    metrics.chain(having).chain(hidden).collect()
}

/// The expression of `metric`: its inline expression, or `AGG(…)` of the metric it names.
pub(in crate::nesting) fn metric_expression(metric: &QueryMetric) -> Option<Expression> {
    match &metric.kind {
        QueryMetricKind::Inline(expression) => Some(expression.clone()),
        QueryMetricKind::Reference(reference) => {
            expression_reference(reference).map(Expression::MetricAggregate)
        }
        QueryMetricKind::Grouping(_) => None,
    }
}

/// The expression of the `GROUP BY` entry `dimension`.
pub(in crate::nesting) fn key_expression(dimension: &QueryDimension) -> Option<Expression> {
    match &dimension.kind {
        QueryDimensionKind::Field { reference } => {
            expression_reference(reference).map(Expression::Reference)
        }
        QueryDimensionKind::Expression(expression) => Some(expression.clone()),
    }
}

/// Whether `left` and `right` are the same expression once regular identifiers are mapped to
/// upper case (E0D-1.1).
pub(in crate::nesting) fn same(left: &Expression, right: &Expression) -> bool {
    normalized(left) == normalized(right)
}

/// `expression` with each regular identifier of its references in upper case.
fn normalized(expression: &Expression) -> Expression {
    let mut expression = expression.clone();
    for_each_reference_mut(&mut expression, &mut |reference| {
        let upper = |identifier: &Identifier| {
            if identifier.is_delimited() {
                identifier.clone()
            } else {
                Identifier::regular(&normalize_unquoted_identifier(identifier.text()))
                    .unwrap_or_else(|| identifier.clone())
            }
        };
        reference.qualifier = reference.qualifier.as_ref().map(upper);
        reference.name = upper(&reference.name);
    });
    expression
}

/// The expression of `metric` with where it is written.
fn located(metric: &QueryMetric) -> Option<(Expression, &QueryLocation)> {
    Some((metric_expression(metric)?, &metric.origin))
}

/// `expression` with each subexpression that is one of the `terms` replaced by its
/// replacement, outermost first.
pub(in crate::nesting) fn replaced(
    expression: &Expression,
    terms: &[(Expression, Expression)],
) -> Expression {
    let mut expression = expression.clone();
    for_each_node_mut(&mut expression, &mut |node| match terms
        .iter()
        .find(|(term, _)| same(term, node))
    {
        Some((_, replacement)) => {
            *node = replacement.clone();
            false
        }
        None => true,
    });
    expression
}

/// The reference to the column `name` of the relation exposed as `alias`, as its field is
/// named (E0D-1.1).
pub(in crate::nesting) fn column(alias: &Identifier, name: &str) -> Option<Reference> {
    Some(Reference {
        qualifier: Some(alias.clone()),
        name: Identifier::delimited(&normalize_unquoted_identifier(name))?,
    })
}

/// The kind of the value column that evaluates `expression`.
pub(in crate::nesting) fn value_kind(expression: &Expression) -> QueryDimensionKind {
    match expression {
        Expression::Reference(reference) => match query_reference(reference) {
            Some(reference) => QueryDimensionKind::Field { reference },
            None => QueryDimensionKind::Expression(expression.clone()),
        },
        _ => QueryDimensionKind::Expression(expression.clone()),
    }
}

/// Whether `expression` reads a field or a value column.
pub(in crate::nesting) fn reads_input(expression: &Expression) -> bool {
    nodes(expression)
        .iter()
        .any(|node| matches!(node, Expression::Reference(_)))
}

/// Whether a metric item of `tree` is a constant column: an expression over no aggregated
/// term, as E1 reads a literal item that `GROUP BY` does not list (SQN-4.2).
#[must_use]
pub fn reads_constant_columns(tree: &QueryTree) -> bool {
    tree.columns().iter().any(|column| match column {
        OutputColumn::Metric(QueryMetric {
            kind: QueryMetricKind::Inline(expression),
            ..
        }) => !nodes(expression).iter().any(|node| {
            matches!(
                node,
                Expression::Aggregate { .. } | Expression::MetricAggregate(_)
            )
        }),
        _ => false,
    })
}

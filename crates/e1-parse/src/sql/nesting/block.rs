//! The checks SQN adds to the second pass of a block: the aggregated blocks of SQN-1.3, the shape
//! of a scalar subquery (SQN-2.5), its correlations (SQN-2.6), `HAVING` (SQN-4.3), `ORDER BY`
//! over `AGG(…)` terms (SQN-4.2) and the `LIMIT` of a nested query (SQN-2.7).

use menura_contracts::normalize_unquoted_identifier;
use menura_model::expression::{BinaryOperator, Expression, Identifier, Reference};
use menura_representations::query_tree::{
    Correlation, QueryFilter, QueryMetric, QueryMetricKind, QueryOrderItem,
};

use crate::sql::BlockContext;
use crate::sql::expression::SqlExpression;
use crate::sql::grouping::{CheckedItem, Items};
use crate::sql::items::SelectItem;
use crate::sql::ordering::{OrderEntry, order_item};
use crate::sql::position::{Failure, location, outside_subset};
use crate::sql::qualified::check_qualified;
use crate::sql::shape::{children, contents_reading, is_subquery};

use super::walk::normalized;

/// Whether the item `item` has an `AGG(…)` term outside its scalar subqueries (SQN-1.3).
pub(in crate::sql) fn has_metric_aggregate(item: &SelectItem) -> bool {
    item.expression
        .tree()
        .is_ok_and(|tree| contents_reading(tree, None).metric_aggregate)
}

/// `EQRY-05` at the first item of an aggregated block with no `AGG(…)` term in its items, its
/// `HAVING` or its `ORDER BY`: a query without aggregation is specified with the ordinary
/// aggregates (E1-4.6 until then).
pub(in crate::sql) fn check_aggregates(
    sql: &str,
    items: &Items,
    aggregated: bool,
    having: Option<&SqlExpression>,
    order: &[OrderEntry],
) -> Result<(), Failure> {
    let reads = |expression: &SqlExpression| {
        expression
            .tree()
            .is_ok_and(|tree| contents_reading(tree, None).metric_aggregate)
    };
    let any = items.iter().any(|checked| checked.kind.is_aggregated())
        || having.is_some_and(reads)
        || order.iter().filter_map(OrderEntry::expression).any(reads);
    if aggregated && !any {
        let start = items
            .first()
            .map_or(0, |checked| checked.item.expression.start);
        return Err(outside_subset(sql, start, "a query with no AGG(…) item"));
    }
    Ok(())
}

/// For a scalar subquery: `EQRY-05` unless it has exactly one item and is aggregated (SQN-2.5).
pub(in crate::sql) fn check_scalar_items(
    sql: &str,
    items: &Items,
    aggregated: bool,
    context: &BlockContext<'_>,
) -> Result<(), Failure> {
    if context.outer.is_none() {
        return Ok(());
    }
    let start =
        |checked: Option<&CheckedItem>| checked.map_or(0, |checked| checked.item.expression.start);
    if items.len() != 1 {
        return Err(outside_subset(
            sql,
            start(items.get(1)),
            "a scalar subquery with more than one SELECT item",
        ));
    }
    if !aggregated {
        return Err(outside_subset(
            sql,
            start(items.first()),
            "a scalar subquery that is not aggregated",
        ));
    }
    Ok(())
}

/// The `WHERE` condition as a query filter, and for a scalar subquery its correlations, which
/// it no longer holds (SQN-3.5); in a query with a join (`joined`), every reference qualified
/// (SQJ-2.4). `None` when only correlations remain.
///
/// # Errors
///
/// The E1-4.12 failure of the condition; `EQRY-05` for an `AGG(…)` term, an aggregate function,
/// `USER_ATTRIBUTE`, an unqualified reference in a query with a join, or an outer reference
/// that is not one side of a correlation (SQN-2.6).
pub(in crate::sql) fn where_filter(
    sql: &str,
    filter: &SqlExpression,
    joined: bool,
    own: &[String],
    context: &BlockContext<'_>,
) -> Result<(Option<QueryFilter>, Vec<Correlation>), Failure> {
    let tree = filter.tree()?;
    let found = contents_reading(tree, Some(context.subqueries));
    if found.metric_aggregate {
        return Err(outside_subset(sql, filter.start, "AGG(…) in WHERE"));
    }
    if let Some(construct) = found.unsupported {
        return Err(outside_subset(sql, filter.start, construct));
    }
    if joined {
        check_qualified(sql, filter, tree)?;
    }
    let (expression, correlations) = match context.outer {
        Some(outer) => split_correlations(sql, filter, tree, &OuterNames { outer, own })?,
        None => (Some(tree.clone()), Vec::new()),
    };
    let filter = expression.map(|expression| QueryFilter {
        origin: location(sql, filter.start),
        expression,
        windowed_calls: Vec::new(),
        literal_origins: filter
            .literal_offsets
            .iter()
            .map(|offset| location(sql, *offset))
            .collect(),
    });
    Ok((filter, correlations))
}

/// The exposed names a scalar subquery reads: those of the containing block, and its own,
/// which hide equal outer ones (SQN-2.6).
struct OuterNames<'names> {
    outer: &'names [String],
    own: &'names [String],
}

impl OuterNames<'_> {
    /// Whether `reference` is an outer reference.
    fn is_outer(&self, reference: &Reference) -> bool {
        reference.qualifier.as_ref().is_some_and(|qualifier| {
            let name = qualifier_name(qualifier);
            self.outer.contains(&name) && !self.own.contains(&name)
        })
    }
}

/// The name `qualifier` after the upper-case mapping, delimited or not, as exposed names are
/// compared (SQJ-2.3).
fn qualifier_name(qualifier: &Identifier) -> String {
    normalize_unquoted_identifier(qualifier.text())
}

/// `tree` without its correlation conjuncts, `None` when none remains, and the correlations, in
/// text order (SQN-2.6, SQN-3.5).
fn split_correlations(
    sql: &str,
    filter: &SqlExpression,
    tree: &Expression,
    names: &OuterNames<'_>,
) -> Result<(Option<Expression>, Vec<Correlation>), Failure> {
    let mut kept: Vec<Expression> = Vec::new();
    let mut correlations = Vec::new();
    for conjunct in conjuncts(tree) {
        if let Some(correlation) = correlation(conjunct, names) {
            correlations.push(correlation);
            continue;
        }
        let mut outer = None;
        visit_references(conjunct, &mut |reference| {
            if outer.is_none() && names.is_outer(reference) {
                outer = Some(reference.clone());
            }
        });
        if let Some(reference) = outer {
            return Err(outside_subset(
                sql,
                filter.start,
                &format!(
                    "the outer reference `{}.{}`, which is not one side of an equality \
                     conjunct of WHERE,",
                    reference.qualifier.as_ref().map_or("", Identifier::text),
                    reference.name.text()
                ),
            ));
        }
        kept.push(conjunct.clone());
    }
    let expression = kept.into_iter().reduce(|left, right| Expression::Binary {
        operator: BinaryOperator::And,
        left: Box::new(left),
        right: Box::new(right),
    });
    Ok((expression, correlations))
}

/// The top-level `AND` conjuncts of `tree`, in written order.
fn conjuncts(tree: &Expression) -> Vec<&Expression> {
    match tree {
        Expression::Binary {
            operator: BinaryOperator::And,
            left,
            right,
        } => {
            let mut found = conjuncts(left);
            found.extend(conjuncts(right));
            found
        }
        other => vec![other],
    }
}

/// The correlation that `conjunct` is: `inner = outer` or `outer = inner`, where `inner` reads
/// the subquery's own relations (SQN-2.6).
fn correlation(conjunct: &Expression, names: &OuterNames<'_>) -> Option<Correlation> {
    let Expression::Binary {
        operator: BinaryOperator::Equal,
        left,
        right,
    } = conjunct
    else {
        return None;
    };
    let (Expression::Reference(left), Expression::Reference(right)) = (&**left, &**right) else {
        return None;
    };
    match (names.is_outer(left), names.is_outer(right)) {
        (false, true) => Some(Correlation {
            inner: left.clone(),
            outer: right.clone(),
        }),
        (true, false) => Some(Correlation {
            inner: right.clone(),
            outer: left.clone(),
        }),
        _ => None,
    }
}

/// Calls `visit` on every reference of `expression` outside `AGG(…)` terms, in written order.
fn visit_references(expression: &Expression, visit: &mut dyn FnMut(&Reference)) {
    if let Expression::Reference(reference) = expression {
        visit(reference);
        return;
    }
    for child in children(expression) {
        visit_references(child, visit);
    }
}

/// The comparison keys of the items `GROUP BY` lists (E1-4.11), and the qualifiers keys remove,
/// against which `HAVING` and correlations are compared.
pub(in crate::sql) struct GroupedKeys {
    keys: Vec<Expression>,
    qualifiers: Vec<String>,
}

impl GroupedKeys {
    /// The keys of the grouped items of `items`.
    pub(in crate::sql) fn of(items: &Items, qualifiers: Vec<String>) -> Self {
        Self {
            keys: items
                .iter()
                .filter(|checked| checked.kind.is_grouped())
                .filter_map(|checked| checked.key.clone())
                .collect(),
            qualifiers,
        }
    }

    /// Whether `expression` is written as a grouped item is.
    pub(in crate::sql) fn contains(&self, expression: &Expression) -> bool {
        let key = normalized(expression, &self.qualifiers);
        self.keys.contains(&key)
    }
}

/// The `HAVING` condition (SQN-4.3, SQN-4.2).
///
/// # Errors
///
/// The E1-4.12 failure of the condition; `EQRY-05` for an aggregate function or
/// `USER_ATTRIBUTE`, or for a reference outside every `AGG(…)` term that is not written as a
/// grouped item.
pub(in crate::sql) fn having_filter(
    sql: &str,
    having: &SqlExpression,
    grouped: &GroupedKeys,
    subqueries: &str,
) -> Result<QueryFilter, Failure> {
    let tree = having.tree()?;
    let found = contents_reading(tree, Some(subqueries));
    if let Some(construct) = found.unsupported {
        return Err(outside_subset(sql, having.start, construct));
    }
    if let Some(reference) = ungrouped_reference(tree, grouped, subqueries) {
        return Err(outside_subset(
            sql,
            having.start,
            &format!(
                "the reference `{}` in HAVING, outside AGG(…) and not a GROUP BY entry,",
                reference.name.text()
            ),
        ));
    }
    Ok(QueryFilter {
        origin: location(sql, having.start),
        expression: tree.clone(),
        windowed_calls: Vec::new(),
        literal_origins: having
            .literal_offsets
            .iter()
            .map(|offset| location(sql, *offset))
            .collect(),
    })
}

/// The first reference of `tree`, in written order, outside every `AGG(…)` term and every part
/// written as a grouped item, that does not stand for a scalar subquery.
fn ungrouped_reference<'tree>(
    tree: &'tree Expression,
    grouped: &GroupedKeys,
    subqueries: &str,
) -> Option<&'tree Reference> {
    if grouped.contains(tree) {
        return None;
    }
    match tree {
        Expression::MetricAggregate(_) => None,
        Expression::Reference(reference) if is_subquery(reference, Some(subqueries)) => None,
        Expression::Reference(reference) => Some(reference),
        other => children(other)
            .into_iter()
            .find_map(|child| ungrouped_reference(child, grouped, subqueries)),
    }
}

/// The ordering terms of `order` and the hidden metrics they read: an `AGG(…)` expression of an
/// aggregated block that no item returns is a metric named by its term (SQN-4.2).
///
/// # Errors
///
/// The E1-4.12 failure of an item; `EQRY-05` for an item that is no output name, no position,
/// no expression written as an item and, in an aggregated block, no `AGG(…)` expression.
pub(in crate::sql) fn ordering(
    sql: &str,
    order: &[OrderEntry],
    items: &Items,
    key: &dyn Fn(&SqlExpression) -> Option<Expression>,
    aggregated: bool,
) -> Result<(Vec<QueryOrderItem>, Vec<QueryMetric>), Failure> {
    let mut terms = Vec::new();
    let mut hidden = Vec::new();
    for entry in order {
        let written = order_item(sql, entry, items, key);
        let expression = entry.expression();
        let reads_metrics = expression
            .and_then(|expression| expression.tree().ok())
            .is_some_and(|tree| contents_reading(tree, None).metric_aggregate);
        match (written, expression) {
            (Ok(term), _) => terms.push(term),
            (Err(_), Some(expression)) if aggregated && reads_metrics => {
                let (term, metric) = hidden_term(sql, entry, expression, items, key, hidden.len())?;
                terms.push(term);
                hidden.extend(metric);
            }
            (Err(failure), _) => return Err(failure),
        }
    }
    Ok((terms, hidden))
}

/// The ordering term of `entry`, whose expression `expression` reads `AGG(…)` terms: the
/// aggregated item written alike, or else a hidden metric, the `count`-th from 0.
fn hidden_term(
    sql: &str,
    entry: &OrderEntry,
    expression: &SqlExpression,
    items: &Items,
    key: &dyn Fn(&SqlExpression) -> Option<Expression>,
    count: usize,
) -> Result<(QueryOrderItem, Option<QueryMetric>), Failure> {
    let tree = expression.tree()?;
    let found = contents_reading(tree, None);
    if found.field_reference {
        return Err(outside_subset(
            sql,
            entry.offset(),
            "an ORDER BY item that mixes field references with AGG(…) terms",
        ));
    }
    if let Some(construct) = found.unsupported {
        return Err(outside_subset(sql, entry.offset(), construct));
    }
    let written = key(expression);
    let same = items.iter().find(|checked| {
        checked.kind.is_aggregated() && written.is_some() && checked.key == written
    });
    let output = match same
        .and_then(|checked| crate::sql::items::output_identifier(&checked.item, &checked.kind))
    {
        Some(output) => menura_representations::names::OutputName::new(output.text()),
        None => {
            menura_representations::names::OutputName::new(&format!("menura.order_{}", count + 1))
        }
    };
    let metric = same.is_none().then(|| QueryMetric {
        kind: match tree {
            Expression::MetricAggregate(reference) => match query_reference(reference) {
                Some(reference) => QueryMetricKind::Reference(reference),
                None => QueryMetricKind::Inline(tree.clone()),
            },
            _ => QueryMetricKind::Inline(tree.clone()),
        },
        output_name: output.clone(),
        origin: location(sql, expression.start),
        literal_origins: expression
            .literal_offsets
            .iter()
            .map(|offset| location(sql, *offset))
            .collect(),
    });
    Ok((entry.term(output, location(sql, entry.offset())), metric))
}

/// The reference `reference` as the parts of a query reference.
fn query_reference(
    reference: &Reference,
) -> Option<menura_representations::query_tree::QueryReference> {
    use menura_representations::query_tree::{QueryReference, ReferencePart};
    let part = |identifier: &Identifier| {
        if identifier.is_delimited() {
            ReferencePart::Delimited(identifier.text().to_owned())
        } else {
            ReferencePart::Regular(identifier.text().to_owned())
        }
    };
    let first = reference.qualifier.as_ref().map(part);
    QueryReference::new(first.into_iter().chain([part(&reference.name)]).collect())
}

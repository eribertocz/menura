//! The terms SQN adds to a block after its items: its `HAVING` condition (SQN-4.3, SQN-4.2)
//! and the `ORDER BY` items over `AGG(…)` terms that no item returns (SQN-4.2).

use menura_model::expression::{Expression, Identifier, Reference};
use menura_representations::names::OutputName;
use menura_representations::query_tree::{
    QueryDimension, QueryDimensionKind, QueryFilter, QueryMetric, QueryMetricKind, QueryOrderItem,
};

use super::block::GroupedKeys;
use crate::sql::expression::SqlExpression;
use crate::sql::grouping::Items;
use crate::sql::ordering::{OrderEntry, order_item};
use crate::sql::position::{Failure, location, outside_subset};
use crate::sql::qualified::check_qualified;
use crate::sql::shape::{contents_reading, is_subquery};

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
pub(super) fn ungrouped_reference<'tree>(
    tree: &'tree Expression,
    grouped: &GroupedKeys,
    subqueries: &str,
) -> Option<&'tree Reference> {
    if grouped.contains(tree) {
        return None;
    }
    match tree {
        Expression::MetricAggregate(_) | Expression::Aggregate { .. } => None,
        Expression::Reference(reference) if is_subquery(reference, Some(subqueries)) => None,
        Expression::Reference(reference) => Some(reference),
        other => other
            .children()
            .into_iter()
            .find_map(|child| ungrouped_reference(child, grouped, subqueries)),
    }
}

/// The ordering terms of a block, and the hidden columns they read (SQN-4.2, SQN-4.9).
pub(in crate::sql) struct Ordering {
    /// The ordering terms, in the order written.
    pub(in crate::sql) terms: Vec<QueryOrderItem>,
    /// The `AGG(…)` expressions of an aggregated block that no item returns.
    pub(in crate::sql) hidden: Vec<QueryMetric>,
    /// The expressions of an unaggregated block that no item returns.
    pub(in crate::sql) hidden_dimensions: Vec<QueryDimension>,
}

/// What the `ORDER BY` of a block may read: whether the block is aggregated, has a join and
/// is `SELECT DISTINCT`.
#[derive(Debug, Clone, Copy)]
pub(in crate::sql) struct OrderedBlock {
    aggregated: bool,
    joined: bool,
    distinct: bool,
}

impl OrderedBlock {
    /// A block aggregated when `aggregated`, with a join when `joined`, `SELECT DISTINCT`
    /// when `distinct`.
    pub(in crate::sql) fn new(aggregated: bool, joined: bool, distinct: bool) -> Self {
        Self {
            aggregated,
            joined,
            distinct,
        }
    }
}

/// The ordering terms of `order` and the hidden columns they read: an `AGG(…)` expression of an
/// aggregated block that no item returns is a metric named by its term (SQN-4.2); an expression
/// of an unaggregated block that no item returns is a value column named by its term (SQN-4.9).
/// In a block with a join (`block`), every reference is qualified (SQJ-2.4). A block with
/// `SELECT DISTINCT`  orders only by what it returns, as in standard SQL (SQN-5.4).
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
    block: OrderedBlock,
) -> Result<Ordering, Failure> {
    let OrderedBlock {
        aggregated,
        joined,
        distinct,
    } = block;
    let mut ordering = Ordering {
        terms: Vec::new(),
        hidden: Vec::new(),
        hidden_dimensions: Vec::new(),
    };
    for entry in order {
        let written = order_item(sql, entry, items, key);
        let expression = entry.expression();
        let reads_metrics = expression
            .and_then(|expression| expression.tree().ok())
            .is_some_and(|tree| contents_reading(tree, None).aggregates());
        let count = ordering
            .hidden
            .len()
            .saturating_add(ordering.hidden_dimensions.len());
        match (written, expression) {
            (Ok(term), _) => ordering.terms.push(term),
            (Err(_), Some(_)) if distinct => {
                return Err(outside_subset(
                    sql,
                    entry.offset(),
                    "an ORDER BY item that SELECT DISTINCT does not return",
                ));
            }
            (Err(_), Some(expression)) if aggregated && reads_metrics => {
                let (term, metric) = hidden_term(sql, entry, expression, items, key, count)?;
                ordering.terms.push(term);
                ordering.hidden.extend(metric);
            }
            (Err(failure), Some(expression)) if !aggregated && !reads_metrics => {
                let (term, dimension) =
                    hidden_dimension(sql, entry, expression, joined, count, failure)?;
                ordering.terms.push(term);
                ordering.hidden_dimensions.push(dimension);
            }
            (Err(failure), _) => return Err(failure),
        }
    }
    Ok(ordering)
}

/// The ordering term of `entry`, an `ORDER BY` item of an unaggregated block that no item
/// returns, and the hidden value column it sorts by, named after the `count` hidden columns
/// before it (SQN-4.9); `failure` when its expression does not parse.
fn hidden_dimension(
    sql: &str,
    entry: &OrderEntry,
    expression: &SqlExpression,
    joined: bool,
    count: usize,
    failure: Failure,
) -> Result<(QueryOrderItem, QueryDimension), Failure> {
    let Ok(tree) = expression.tree() else {
        return Err(failure);
    };
    if let Some(construct) = contents_reading(tree, None).unsupported {
        return Err(outside_subset(sql, entry.offset(), construct));
    }
    if joined {
        check_qualified(sql, expression, tree)?;
    }
    let output = OutputName::new(&format!("menura.order_{}", count.saturating_add(1)));
    let dimension = QueryDimension {
        kind: match tree {
            Expression::Reference(reference) => match query_reference(reference) {
                Some(reference) => QueryDimensionKind::Field { reference },
                None => QueryDimensionKind::Expression(tree.clone()),
            },
            _ => QueryDimensionKind::Expression(tree.clone()),
        },
        output_name: output.clone(),
        origin: location(sql, expression.start),
    };
    Ok((entry.term(output, location(sql, entry.offset())), dimension))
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
        None => menura_representations::names::OutputName::new(&format!(
            "menura.order_{}",
            count.saturating_add(1)
        )),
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

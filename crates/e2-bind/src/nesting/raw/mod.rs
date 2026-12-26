//! The ordinary aggregates of a block (SQN-4.1, SQN-4.5): their *raw branch* counts the rows
//! of the block after its joins and `WHERE` one by one, without deduplication and without
//! summary (SQN-7.1).
//!
//! A block whose aggregated terms are all ordinary aggregates reads a *value block*: the
//! unaggregated block of its `FROM`, joins and `WHERE`, whose columns are its `GROUP BY`
//! entries and the arguments of its aggregates. Each aggregate becomes `AGG(…)` of a metric
//! of the virtual dataset of the value block, one relation without row identity, so nothing
//! deduplicates its rows. A block that also has `AGG(…)` terms becomes the unaggregated join
//! of two blocks over its `FROM`: one with its `AGG(…)` terms and one with its ordinary
//! aggregates, each grouped by its `GROUP BY` entries, matched on them with `IS NOT DISTINCT
//! FROM`, or crossed without `GROUP BY` (SQN-4.5 step 1).
//!
//! With grouping sets (SQG-1.2), the value block keeps its rows and the block that reads it
//! is grouped by the grouping sets; joined blocks are each grouped by them and also matched
//! on the grouping set of each row.

mod grouping;
mod join;
mod subqueries;
pub(super) mod terms;

pub use terms::reads_constant_columns;

use menura_model::expression::{AggregateCall, Expression, Identifier, Literal};
use menura_representations::columns::OutputColumn;
use menura_representations::names::OutputName;
use menura_representations::origin::QueryLocation;
use menura_representations::query_tree::{
    NestedRelation, QueryDimension, QueryMetric, QueryMetricKind, QueryNesting, QueryRelation,
    QueryTree, QueryTreeParts,
};

use super::types::VirtualMetric;
use subqueries::{Placed, inner_filters};
use terms::{Terms, column, key_expression, reads_input, replaced, value_kind};

/// A block with ordinary aggregates, rewritten.
pub(super) struct RawRewrite {
    /// The block that replaces it.
    pub(super) tree: QueryTree,
    /// The metrics of the virtual dataset of its value block; empty when the block is the
    /// join of its two parts, whose raw part has its own.
    pub(super) metrics: Vec<VirtualMetric>,
}

/// The rewrite of `tree` when it is an aggregated block with ordinary aggregates, with a
/// constant column, or with grouping sets and a scalar subquery evaluated per group; `None`
/// otherwise. Such a subquery reads the keys of each grouping set, NULL in the rows of the sets
/// without them, so it is joined to the rows of the grouping sets (SQG-1.2, SQN-2.6). A
/// constant column, a literal item that `GROUP BY` does not list (SQN-4.2), is evaluated by the
/// unaggregated block that reads the aggregated terms.
pub(super) fn rewritten(tree: &QueryTree) -> Option<RawRewrite> {
    let aggregated = tree.nesting().is_none_or(|nesting| !nesting.unaggregated);
    let relation = tree.relation()?;
    if !aggregated {
        return None;
    }
    let mut terms = Terms::of(tree);
    let placed = subqueries::placed(tree)?;
    let grouped_subqueries = tree.grouping().is_some() && !placed.outer.is_empty();
    let constant = reads_constant_columns(tree);
    if terms.raw.is_empty() && !grouped_subqueries && !constant {
        return None;
    }
    if terms.raw.is_empty() && terms.measured.is_empty() {
        // A part needs an aggregated column in the grouping set without key: a hidden
        // `COUNT(*)`, which no column reads.
        terms.raw.push(Expression::Aggregate {
            call: AggregateCall::CountRows,
            filter: None,
        });
    }
    if terms.measured.is_empty() && placed.outer.is_empty() && !constant {
        raw_only(tree, relation, &terms, &placed)
    } else {
        join::joined(tree, relation, &terms, &placed)
    }
}

/// Whether a `SELECT` item, the `HAVING` or a hidden `ORDER BY` term of `tree` has an ordinary
/// aggregate (SQN-4.1).
#[must_use]
pub fn reads_ordinary_aggregates(tree: &QueryTree) -> bool {
    !Terms::of(tree).raw.is_empty()
}

/// The alias of a relation that the compiler adds to the block of `tree`: the qualifier of
/// its scalar subqueries, which no relation of the statement writes, followed by `role`.
pub(super) fn added_alias(tree: &QueryTree, role: &str) -> Option<Identifier> {
    let qualifier = tree
        .nesting()
        .map_or("$", |nesting| nesting.subquery_qualifier.as_str());
    Identifier::delimited(&format!("{qualifier}{role}"))
}

/// The role of the relation exposed as `alias` when the compiler added it to a block with
/// ordinary aggregates or window functions; `None` for a relation as written.
pub(super) fn added_role<'alias>(
    alias: &'alias Identifier,
    qualifier: &str,
) -> Option<&'alias str> {
    let role = alias.text().strip_prefix(qualifier)?;
    (alias.is_delimited() && (ROLES.contains(&role) || role == WINDOWS)).then_some(role)
}

/// The roles of the relations the compiler adds.
const ROLES: [&str; 3] = [VALUES, "aggregates", "raw"];

/// The role of the relation of the rows the ordinary aggregates of a block read.
pub(super) const VALUES: &str = "values";

/// The role of the relation the compiler adds to compute the window functions of a block.
pub(super) const WINDOWS: &str = "windows";

/// The output name of the `GROUP BY` entry `number`, from 1, in an added relation.
fn key_name(number: usize) -> String {
    format!("menura.key_{number}")
}

/// The rewrite of `tree`, whose aggregated terms `terms` are all ordinary aggregates and whose
/// scalar subqueries `placed` are all in `WHERE`.
fn raw_only(
    tree: &QueryTree,
    relation: &QueryRelation,
    terms: &Terms,
    placed: &Placed,
) -> Option<RawRewrite> {
    let alias = added_alias(tree, VALUES)?;
    let keys = keys(tree);
    let mut values: Vec<QueryDimension> = keys
        .iter()
        .enumerate()
        .map(|(index, (dimension, _))| QueryDimension {
            output_name: OutputName::new(&key_name(index.saturating_add(1))),
            ..dimension.clone()
        })
        .collect();
    let mut replacements = key_replacements(&keys, &alias)?;
    let mut metrics = Vec::new();
    for (index, aggregate) in terms.raw.iter().enumerate() {
        let name = format!("menura.raw_{}", index.saturating_add(1));
        let origin = terms.raw_origins.get(index).unwrap_or(&relation.origin);
        let expression = valued(aggregate, &mut values, index.saturating_add(1), origin);
        metrics.push(VirtualMetric {
            name: menura_contracts::normalize_unquoted_identifier(&name),
            expression,
        });
        let reference = column(&alias, &name)?;
        replacements.push((aggregate.clone(), Expression::MetricAggregate(reference)));
    }
    if values.is_empty() {
        values.push(row_column(&relation.origin));
    }
    let value_block = value_tree(tree, relation.clone(), values, placed);
    let columns = tree
        .columns()
        .iter()
        .map(|column| match column {
            OutputColumn::Dimension(dimension) => {
                let position = keys.iter().position(|(key, _)| key == dimension);
                Some(OutputColumn::Dimension(QueryDimension {
                    kind: value_kind(&Expression::Reference(column_at(&alias, position)?)),
                    ..dimension.clone()
                }))
            }
            OutputColumn::Metric(metric) => Some(OutputColumn::Metric(rewritten_metric(
                metric,
                &replacements,
            ))),
        })
        .collect::<Option<Vec<_>>>()?;
    let reader = reader_tree(tree, relation, &alias, value_block, columns, &replacements);
    Some(RawRewrite {
        tree: reader,
        metrics,
    })
}

/// The one column of a value block that has neither `GROUP BY` entry nor argument, as for
/// `COUNT(*)` alone: TRUE for each row, so that the block has a column.
fn row_column(origin: &QueryLocation) -> QueryDimension {
    QueryDimension {
        kind: value_kind(&Expression::Literal(Literal::Boolean(true))),
        output_name: OutputName::new("menura.row"),
        origin: origin.clone(),
    }
}

/// The reference to the `GROUP BY` entry at `position` of the relation exposed as `alias`.
fn column_at(
    alias: &Identifier,
    position: Option<usize>,
) -> Option<menura_model::expression::Reference> {
    column(alias, &key_name(position?.saturating_add(1)))
}

/// The `GROUP BY` entries of `tree`, its dimension items that read no scalar subquery, each
/// with its expression.
fn keys(tree: &QueryTree) -> Vec<(QueryDimension, Expression)> {
    let qualifier = tree
        .nesting()
        .map(|nesting| nesting.subquery_qualifier.as_str());
    tree.columns()
        .iter()
        .filter_map(|column| match column {
            OutputColumn::Dimension(dimension) => {
                let expression = key_expression(dimension)?;
                (!qualifier.is_some_and(|qualifier| reads_subquery(&expression, qualifier)))
                    .then(|| (dimension.clone(), expression))
            }
            OutputColumn::Metric(_) => None,
        })
        .collect()
}

/// Whether `expression` reads a placeholder of a scalar subquery, qualified by `qualifier`.
fn reads_subquery(expression: &Expression, qualifier: &str) -> bool {
    crate::walk::nodes(expression).iter().any(|node| {
        matches!(node, Expression::Reference(reference)
        if reference.qualifier.as_ref().is_some_and(|written| {
            written.is_delimited() && written.text() == qualifier
        }))
    })
}

/// Each `GROUP BY` entry of `keys` with the column of the relation `alias` that holds it.
fn key_replacements(
    keys: &[(QueryDimension, Expression)],
    alias: &Identifier,
) -> Option<Vec<(Expression, Expression)>> {
    keys.iter()
        .enumerate()
        .map(|(index, (_, expression))| {
            Some((
                expression.clone(),
                Expression::Reference(column(alias, &key_name(index.saturating_add(1)))?),
            ))
        })
        .collect()
}

/// `aggregate`, the `number`-th ordinary aggregate, as the expression of a metric of the
/// value block: each argument that reads a field becomes a value column added to `values`,
/// read by its field name.
fn valued(
    aggregate: &Expression,
    values: &mut Vec<QueryDimension>,
    number: usize,
    origin: &QueryLocation,
) -> Expression {
    let mut expression = aggregate.clone();
    let mut part: usize = 0;
    crate::walk::for_each_node_mut(&mut expression, &mut |node| {
        if matches!(node, Expression::Aggregate { .. }) || !reads_input(node) {
            return true;
        }
        part = part.saturating_add(1);
        let name = format!("menura.value_{number}_{part}");
        values.push(QueryDimension {
            kind: value_kind(node),
            output_name: OutputName::new(&name),
            origin: origin.clone(),
        });
        if let Some(identifier) =
            Identifier::delimited(&menura_contracts::normalize_unquoted_identifier(&name))
        {
            *node = Expression::Reference(menura_model::expression::Reference {
                qualifier: None,
                name: identifier,
            });
        }
        false
    });
    expression
}

/// `metric` with its aggregated terms and `GROUP BY` entries replaced by `replacements`.
fn rewritten_metric(
    metric: &QueryMetric,
    replacements: &[(Expression, Expression)],
) -> QueryMetric {
    match terms::metric_expression(metric) {
        Some(expression) => QueryMetric {
            kind: QueryMetricKind::Inline(replaced(&expression, replacements)),
            ..metric.clone()
        },
        None => metric.clone(),
    }
}

/// The value block of `tree`: its `FROM`, joins and `WHERE` with the subqueries of `WHERE`
/// in `placed`, unaggregated, with the columns `values`.
fn value_tree(
    tree: &QueryTree,
    relation: QueryRelation,
    values: Vec<QueryDimension>,
    placed: &Placed,
) -> QueryTree {
    let mut nesting = empty_nesting(tree);
    nesting.relations = tree
        .nesting()
        .map_or_else(Vec::new, |written| written.relations.clone());
    nesting.subqueries.clone_from(&placed.inner);
    nesting.unaggregated = true;
    let parts = QueryTreeParts {
        filters: inner_filters(tree, placed),
        joins: tree.joins().to_vec(),
        nesting: Some(Box::new(nesting)),
        ..QueryTreeParts::default()
    };
    QueryTree::in_select_order(
        relation,
        values.into_iter().map(OutputColumn::Dimension).collect(),
        tree.time().clone(),
        parts,
    )
}

/// A nesting of the block of `tree` with nothing in it but its qualifier.
pub(super) fn empty_nesting(tree: &QueryTree) -> QueryNesting {
    QueryNesting {
        ctes: Vec::new(),
        relations: Vec::new(),
        subqueries: Vec::new(),
        subquery_qualifier: tree.nesting().map_or_else(
            || "$".to_owned(),
            |nesting| nesting.subquery_qualifier.clone(),
        ),
        having: None,
        hidden_metrics: Vec::new(),
        hidden_dimensions: Vec::new(),
        unaggregated: false,
        distinct: false,
        windows: Vec::new(),
    }
}

/// The relation, exposed as `alias`, that stands for a query the compiler adds in place of
/// `relation`, the first relation of the block.
pub(super) fn added_relation(relation: &QueryRelation, alias: &Identifier) -> QueryRelation {
    QueryRelation {
        model: relation.model.clone(),
        dataset: alias.clone(),
        alias: Some(alias.clone()),
        origin: relation.origin.clone(),
    }
}

/// The block that replaces `tree`: `columns` over the query `inner`, exposed as `alias`, with
/// the grouping sets, `HAVING`, hidden `ORDER BY` terms, `DISTINCT`, order and limit of
/// `tree`, their terms replaced by `replacements`. Each column keeps its output position, so
/// the grouping sets and grouping items of `tree` hold as written (SQG-1.2).
fn reader_tree(
    tree: &QueryTree,
    relation: &QueryRelation,
    alias: &Identifier,
    inner: QueryTree,
    columns: Vec<OutputColumn<QueryDimension, QueryMetric>>,
    replacements: &[(Expression, Expression)],
) -> QueryTree {
    let written = tree.nesting();
    let mut nesting = empty_nesting(tree);
    nesting.relations = vec![Some(NestedRelation::Derived(Box::new(inner)))];
    nesting.having = written
        .and_then(|written| written.having.clone())
        .map(|mut having| {
            having.expression = replaced(&having.expression, replacements);
            having
        });
    nesting.hidden_metrics = written
        .into_iter()
        .flat_map(|written| &written.hidden_metrics)
        .map(|metric| rewritten_metric(metric, replacements))
        .collect();
    nesting.distinct = written.is_some_and(|written| written.distinct);
    let parts = QueryTreeParts {
        order: tree.order().to_vec(),
        limit: tree.limit().cloned(),
        nesting: Some(Box::new(nesting)),
        grouping: tree.grouping().cloned(),
        ..QueryTreeParts::default()
    };
    QueryTree::in_select_order(
        added_relation(relation, alias),
        columns,
        tree.time().clone(),
        parts,
    )
}

//! A block with both `AGG(…)` terms and ordinary aggregates: the unaggregated join of its
//! `AGG(…)` part and its raw part, each grouped by its `GROUP BY` entries (SQN-4.5 step 1).
//! A block with ordinary aggregates alone and a scalar subquery evaluated per group is the
//! unaggregated block over its raw part alone, which the subquery is joined to; so is a block
//! with grouping sets and such a subquery over its `AGG(…)` part alone.

use menura_model::expression::{BinaryOperator, Expression, Identifier};
use menura_representations::columns::OutputColumn;
use menura_representations::names::OutputName;
use menura_representations::origin::QueryLocation;
use menura_representations::query_tree::{
    JoinSides, NestedRelation, QueryDimension, QueryFilter, QueryJoin, QueryJoinCondition,
    QueryMetric, QueryMetricKind, QueryRelation, QueryTree, QueryTreeParts, RelationJoinKind,
};

use super::grouping::{PartGrouping, item_name, key_positions, part_grouping};
use super::subqueries::{Placed, inner_filters, outer_subqueries, with_subqueries};
use super::terms::{Terms, column, metric_expression, replaced, value_kind};
use super::{
    RawRewrite, added_alias, added_relation, empty_nesting, key_name, key_replacements, keys,
};

/// The rewrite of `tree`, whose first relation is `relation`, with both kinds of `terms` and
/// its scalar subqueries `placed`.
pub(super) fn joined(
    tree: &QueryTree,
    relation: &QueryRelation,
    terms: &Terms,
    placed: &Placed,
) -> Option<RawRewrite> {
    let measured_alias = added_alias(tree, "aggregates")?;
    let raw_alias = added_alias(tree, "raw")?;
    let keys = keys(tree);
    let grouping = match tree.grouping() {
        Some(_) => Some(part_grouping(tree, &key_positions(tree, &keys))?),
        None => None,
    };
    let layout = Layout {
        tree,
        relation,
        placed,
        keys: &keys,
        grouping: grouping.as_ref(),
    };
    let (reader_alias, parts, joins) = layout.parts(terms, (&measured_alias, &raw_alias));
    let key_columns = key_replacements(&keys, reader_alias)?;
    let subqueries = outer_subqueries(placed, &key_columns)?;
    let mut replacements = key_columns;
    replacements.extend(placed.outer_replacements.iter().cloned());
    for (prefix, alias, list) in [
        ("measure", &measured_alias, &terms.measured),
        ("raw", &raw_alias, &terms.raw),
    ] {
        for (index, term) in list.iter().enumerate() {
            let reference = column(
                alias,
                &format!("menura.{prefix}_{}", index.saturating_add(1)),
            )?;
            replacements.push((term.clone(), Expression::Reference(reference)));
        }
    }
    let reader = reader(tree, relation, reader_alias, (parts, joins), &replacements)?;
    let reader = with_subqueries(reader, subqueries);
    Some(RawRewrite {
        tree: reader,
        metrics: Vec::new(),
    })
}

/// What the parts of a block are made of.
struct Layout<'tree> {
    /// The block.
    tree: &'tree QueryTree,
    /// Its first relation.
    relation: &'tree QueryRelation,
    /// Its scalar subqueries.
    placed: &'tree Placed,
    /// Its `GROUP BY` entries.
    keys: &'tree [(QueryDimension, Expression)],
    /// The grouping of its parts, when it has grouping sets.
    grouping: Option<&'tree PartGrouping>,
}

impl Layout<'_> {
    /// The parts of the block for `terms`, the joins between them, and the alias of the part
    /// it reads its keys from, among `aliases`: that of its `AGG(…)` part, then of its raw part.
    fn parts<'alias>(
        &self,
        terms: &Terms,
        (measured_alias, raw_alias): (&'alias Identifier, &'alias Identifier),
    ) -> (&'alias Identifier, Vec<QueryTree>, Vec<QueryJoin>) {
        match (terms.measured.is_empty(), terms.raw.is_empty()) {
            (true, false) => (
                raw_alias,
                vec![self.part("raw", (&terms.raw, &terms.raw_origins), true)],
                Vec::new(),
            ),
            (_, true) => (
                measured_alias,
                vec![self.part("measure", (&terms.measured, &[]), true)],
                Vec::new(),
            ),
            (false, false) => {
                let count =
                    self.keys
                        .len()
                        .saturating_mul(if self.grouping.is_some() { 2 } else { 1 });
                let join = raw_join(count, measured_alias, raw_alias, self.relation);
                let parts = vec![
                    self.part("measure", (&terms.measured, &[]), true),
                    self.part("raw", (&terms.raw, &terms.raw_origins), false),
                ];
                (measured_alias, parts, vec![join])
            }
        }
    }

    /// The part of the terms `list`, named `menura.<prefix>_<number>`: its `GROUP BY` entries,
    /// then, with grouping sets, the `GROUPING (…)` of each, then the terms, then, when
    /// `with_items`, the grouping items of the block.
    fn part(
        &self,
        prefix: &str,
        list: (&[Expression], &[QueryLocation]),
        with_items: bool,
    ) -> QueryTree {
        let mut columns: Vec<_> = self
            .keys
            .iter()
            .enumerate()
            .map(|(index, (dimension, _))| {
                OutputColumn::Dimension(QueryDimension {
                    output_name: OutputName::new(&key_name(index.saturating_add(1))),
                    ..dimension.clone()
                })
            })
            .collect();
        if let Some(grouping) = self.grouping {
            columns.extend(grouping.discriminators.iter().cloned());
        }
        columns.extend(term_columns(prefix, list, self.relation));
        if let Some(grouping) = self.grouping.filter(|_| with_items) {
            columns.extend(grouping.items.iter().cloned());
        }
        let sets = self.grouping.map(|grouping| grouping.sets.clone());
        part_tree(self.tree, self.relation, (columns, sets), self.placed)
    }
}

/// The join of the raw part, exposed as `raw_alias`, to the `AGG(…)` part, exposed as
/// `measured_alias`, on their first `count` key columns; a cross join without one.
fn raw_join(
    count: usize,
    measured_alias: &Identifier,
    raw_alias: &Identifier,
    relation: &QueryRelation,
) -> QueryJoin {
    QueryJoin {
        kind: if count == 0 {
            RelationJoinKind::Cross
        } else {
            RelationJoinKind::Inner
        },
        relation: added_relation(relation, raw_alias),
        condition: key_condition(count, measured_alias, raw_alias, relation),
        using: None,
        sides: JoinSides::chain(0),
    }
}

/// A metric column for each term of `list`, named `menura.<prefix>_<number>`, written where
/// its origin in `origins` is, or at `relation` without one.
fn term_columns<'list>(
    prefix: &'list str,
    (list, origins): (&'list [Expression], &'list [QueryLocation]),
    relation: &'list QueryRelation,
) -> impl Iterator<Item = OutputColumn<QueryDimension, QueryMetric>> + 'list {
    list.iter().enumerate().map(move |(index, term)| {
        OutputColumn::Metric(QueryMetric {
            kind: QueryMetricKind::Inline(term.clone()),
            output_name: OutputName::new(&format!("menura.{prefix}_{}", index.saturating_add(1))),
            origin: origins.get(index).unwrap_or(&relation.origin).clone(),
            literal_origins: Vec::new(),
        })
    })
}

/// The block of `tree` over its own `FROM`, joins and `WHERE`, with the subqueries of `WHERE`
/// in `placed`, the columns `columns` and the grouping sets `sets`.
fn part_tree(
    tree: &QueryTree,
    relation: &QueryRelation,
    (columns, sets): (
        Vec<OutputColumn<QueryDimension, QueryMetric>>,
        Option<menura_representations::grouping::GroupingSets>,
    ),
    placed: &Placed,
) -> QueryTree {
    let mut nesting = empty_nesting(tree);
    nesting.relations = tree
        .nesting()
        .map_or_else(Vec::new, |written| written.relations.clone());
    nesting.subqueries.clone_from(&placed.inner);
    let parts = QueryTreeParts {
        filters: inner_filters(tree, placed),
        joins: tree.joins().to_vec(),
        nesting: Some(Box::new(nesting)),
        grouping: sets,
        ..QueryTreeParts::default()
    };
    QueryTree::in_select_order(relation.clone(), columns, tree.time().clone(), parts)
}

/// The condition that matches the `count` `GROUP BY` entries of the parts `left` and `right`,
/// NULL matching NULL; `None` without entry.
fn key_condition(
    count: usize,
    left: &Identifier,
    right: &Identifier,
    relation: &QueryRelation,
) -> Option<QueryJoinCondition> {
    let expression = (1..=count)
        .filter_map(|number| {
            Some(Expression::IsDistinctFrom {
                left: Box::new(Expression::Reference(column(left, &key_name(number))?)),
                right: Box::new(Expression::Reference(column(right, &key_name(number))?)),
                negated: true,
            })
        })
        .reduce(|left, right| Expression::Binary {
            operator: BinaryOperator::And,
            left: Box::new(left),
            right: Box::new(right),
        })?;
    Some(QueryJoinCondition {
        expression,
        origin: relation.origin.clone(),
        literal_origins: Vec::new(),
    })
}

/// The unaggregated block over the parts and joins `blocks`, with the columns,
/// `HAVING` (as `WHERE`), hidden `ORDER BY` terms, `DISTINCT`, order and limit of `tree`,
/// their terms replaced by `replacements`.
fn reader(
    tree: &QueryTree,
    relation: &QueryRelation,
    alias: &Identifier,
    (parts, joins): (Vec<QueryTree>, Vec<QueryJoin>),
    replacements: &[(Expression, Expression)],
) -> Option<QueryTree> {
    let columns = reader_columns(tree, alias, replacements)?;
    let written = tree.nesting();
    let mut nesting = empty_nesting(tree);
    nesting.relations = parts
        .into_iter()
        .map(|part| Some(NestedRelation::Derived(Box::new(part))))
        .collect();
    nesting.hidden_dimensions = written
        .into_iter()
        .flat_map(|written| &written.hidden_metrics)
        .map(|metric| metric_value(metric, replacements))
        .collect::<Option<Vec<_>>>()?;
    nesting.unaggregated = true;
    nesting.distinct = written.is_some_and(|written| written.distinct);
    let filters: Vec<QueryFilter> = written
        .and_then(|written| written.having.clone())
        .map(|mut having| {
            having.expression = replaced(&having.expression, replacements);
            having
        })
        .into_iter()
        .collect();
    let parts = QueryTreeParts {
        filters,
        joins,
        order: tree.order().to_vec(),
        limit: tree.limit().cloned(),
        nesting: Some(Box::new(nesting)),
        ..QueryTreeParts::default()
    };
    Some(QueryTree::in_select_order(
        added_relation(relation, alias),
        columns,
        tree.time().clone(),
        parts,
    ))
}

/// The columns of the unaggregated block over the parts of `tree`: its own, their terms
/// replaced by `replacements`, each grouping item read from the part exposed as `alias`.
fn reader_columns(
    tree: &QueryTree,
    alias: &Identifier,
    replacements: &[(Expression, Expression)],
) -> Option<Vec<OutputColumn<QueryDimension, QueryMetric>>> {
    let mut items: usize = 0;
    tree.columns()
        .iter()
        .map(|written| {
            Some(OutputColumn::Dimension(match written {
                OutputColumn::Dimension(dimension) => value(
                    &dimension.output_name,
                    &super::terms::key_expression(dimension)?,
                    dimension.origin.clone(),
                    replacements,
                ),
                OutputColumn::Metric(QueryMetric {
                    kind: QueryMetricKind::Grouping(_),
                    output_name,
                    origin,
                    ..
                }) => {
                    items = items.saturating_add(1);
                    let item = Expression::Reference(column(alias, &item_name(items))?);
                    value(output_name, &item, origin.clone(), &[])
                }
                OutputColumn::Metric(metric) => metric_value(metric, replacements)?,
            }))
        })
        .collect()
}

/// The value column `output_name` of the joined block: `expression` with `replacements`.
fn value(
    output_name: &OutputName,
    expression: &Expression,
    origin: menura_representations::origin::QueryLocation,
    replacements: &[(Expression, Expression)],
) -> QueryDimension {
    QueryDimension {
        kind: value_kind(&replaced(expression, replacements)),
        output_name: output_name.clone(),
        origin,
    }
}

/// The value column of the joined block that replaces `metric`.
fn metric_value(
    metric: &QueryMetric,
    replacements: &[(Expression, Expression)],
) -> Option<QueryDimension> {
    Some(value(
        &metric.output_name,
        &metric_expression(metric)?,
        metric.origin.clone(),
        replacements,
    ))
}

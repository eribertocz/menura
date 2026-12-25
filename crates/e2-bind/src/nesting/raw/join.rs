//! A block with both `AGG(…)` terms and ordinary aggregates: the unaggregated join of its
//! `AGG(…)` part and its raw part, each grouped by its `GROUP BY` entries (SQN-4.5 step 1).

use menura_model::expression::{BinaryOperator, Expression, Identifier};
use menura_representations::columns::OutputColumn;
use menura_representations::names::OutputName;
use menura_representations::query_tree::{
    JoinSides, NestedRelation, QueryDimension, QueryFilter, QueryJoin, QueryJoinCondition,
    QueryMetric, QueryMetricKind, QueryRelation, QueryTree, QueryTreeParts, RelationJoinKind,
};

use super::terms::{Terms, column, metric_expression, replaced, value_kind};
use super::{
    RawRewrite, added_alias, added_relation, empty_nesting, key_name, key_replacements, keys,
};

/// The rewrite of `tree`, whose first relation is `relation`, with both kinds of `terms`.
pub(super) fn joined(
    tree: &QueryTree,
    relation: &QueryRelation,
    terms: &Terms,
) -> Option<RawRewrite> {
    let measured_alias = added_alias(tree, "aggregates")?;
    let raw_alias = added_alias(tree, "raw")?;
    let keys = keys(tree);
    let key_columns: Vec<_> = keys
        .iter()
        .enumerate()
        .map(|(index, (dimension, _))| {
            OutputColumn::Dimension(QueryDimension {
                output_name: OutputName::new(&key_name(index + 1)),
                ..dimension.clone()
            })
        })
        .collect();
    let part = |prefix: &str, list: &[Expression]| {
        let mut columns = key_columns.clone();
        columns.extend(term_columns(prefix, list, relation));
        part_tree(tree, relation, columns)
    };
    let measured = part("measure", &terms.measured);
    let raw = part("raw", &terms.raw);
    let mut replacements = key_replacements(&keys, &measured_alias)?;
    for (prefix, alias, list) in [
        ("measure", &measured_alias, &terms.measured),
        ("raw", &raw_alias, &terms.raw),
    ] {
        for (index, term) in list.iter().enumerate() {
            let reference = column(alias, &format!("menura.{prefix}_{}", index + 1))?;
            replacements.push((term.clone(), Expression::Reference(reference)));
        }
    }
    let join = raw_join(keys.len(), &measured_alias, &raw_alias, relation);
    let reader = reader(
        tree,
        relation,
        &measured_alias,
        [measured, raw],
        join,
        &replacements,
    )?;
    Some(RawRewrite {
        tree: reader,
        metrics: Vec::new(),
    })
}

/// The join of the raw part, exposed as `raw_alias`, to the `AGG(…)` part, exposed as
/// `measured_alias`, on their `count` `GROUP BY` entries; a cross join without entry.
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

/// A metric column for each term of `list`, named `menura.<prefix>_<number>`.
fn term_columns<'list>(
    prefix: &'list str,
    list: &'list [Expression],
    relation: &'list QueryRelation,
) -> impl Iterator<Item = OutputColumn<QueryDimension, QueryMetric>> + 'list {
    list.iter().enumerate().map(move |(index, term)| {
        OutputColumn::Metric(QueryMetric {
            kind: QueryMetricKind::Inline(term.clone()),
            output_name: OutputName::new(&format!("menura.{prefix}_{}", index + 1)),
            origin: relation.origin.clone(),
            literal_origins: Vec::new(),
        })
    })
}

/// The block of `tree` over its own `FROM`, joins and `WHERE`, with the columns `columns`.
fn part_tree(
    tree: &QueryTree,
    relation: &QueryRelation,
    columns: Vec<OutputColumn<QueryDimension, QueryMetric>>,
) -> QueryTree {
    let mut nesting = empty_nesting(tree);
    nesting.relations = tree
        .nesting()
        .map_or_else(Vec::new, |written| written.relations.clone());
    let parts = QueryTreeParts {
        filters: tree.filters().to_vec(),
        joins: tree.joins().to_vec(),
        nesting: Some(Box::new(nesting)),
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

/// The unaggregated block over the two parts `parts`, joined by `join`, with the columns,
/// `HAVING` (as `WHERE`), hidden `ORDER BY` terms, `DISTINCT`, order and limit of `tree`,
/// their terms replaced by `replacements`.
fn reader(
    tree: &QueryTree,
    relation: &QueryRelation,
    alias: &Identifier,
    parts: [QueryTree; 2],
    join: QueryJoin,
    replacements: &[(Expression, Expression)],
) -> Option<QueryTree> {
    let columns = tree
        .columns()
        .iter()
        .map(|column| {
            Some(OutputColumn::Dimension(match column {
                OutputColumn::Dimension(dimension) => value(
                    &dimension.output_name,
                    &super::terms::key_expression(dimension)?,
                    dimension.origin.clone(),
                    replacements,
                ),
                OutputColumn::Metric(metric) => metric_value(metric, replacements)?,
            }))
        })
        .collect::<Option<Vec<_>>>()?;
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
        joins: vec![join],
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

//! The SQL form (E1-4): the version 1 subset of Apache Ossie Layer 2, parsed into the same
//! query tree as the wide-table form (E1-5).
//!
//! A statement may hold nested queries (SQN-2): the `nesting` module splits it into blocks and
//! checks them in the order of SQN-2.8. Each block is read in two passes, which report the
//! first failure in the order of E1-4.11. The first reads its structure: the tokens, the
//! clauses, the relation and every expression, in text order (E1-4.5, the statement-level
//! constructs outside the subset, and E1-4.12). The second checks the items clause by clause:
//! the `SELECT` items in order (E1-4.8, `EQRY-13`), `WHERE`, `GROUP BY` (E1-4.7), `HAVING`,
//! `ORDER BY`, then `LIMIT`.

mod clauses;
mod cursor;
mod expression;
mod first_pass;
mod from;
mod group_elements;
mod grouping;
mod grouping_calls;
mod grouping_items;
mod grouping_sets;
mod items;
mod lexer;
mod nesting;
mod numbers;
mod ordering;
mod position;
mod qualified;
mod relation;
mod shape;
#[cfg(test)]
mod tests;
mod tree;
mod using;

use std::ops::Range;

use menura_contracts::normalize_unquoted_identifier;
use menura_model::expression::Identifier;
use menura_representations::grouping::GroupingSets;
use menura_representations::query_tree::{
    Correlation, JoinSides, QueryDimension, QueryFilter, QueryJoin, QueryJoinCondition, QueryLimit,
    QueryMetric, QueryTree, QueryTreeParts, QueryWindow, join_order,
};
use menura_representations::time::QueryTime;

use crate::error::ParseError;
use expression::{SqlExpression, comparison_key};
use first_pass::WrittenQuery;
use first_pass::{ReadBlock, read_block};
use from::{WrittenFrom, WrittenJoin};
use group_elements::Grouping;
use grouping::{CheckedItem, check_grouping, resolve_constants};
use grouping_items::grouping_calls_of_items;
use items::{SelectItem, comparison_name, item_kind};
use lexer::Token;
use ordering::limit;
use position::{Failure, location, outside_subset};
use qualified::check_qualified;
use shape::contents;

/// Parses the SQL text `sql` of a query whose time is `time` into its query tree.
///
/// # Errors
///
/// The first failure in the order of E1-4.11: `EQRY-05` for a text that does not parse
/// (E1-4.5) or a construct outside the subset (E1-4, E1-4.6 to E1-4.8), `E0F-02` for an
/// expression that parses with a construct outside the E0F-2 subset (E1-4.12), and `EQRY-13`
/// for an item without its required alias, all located at `/sql` with the line and column in
/// the message.
pub(crate) fn sql_tree(sql: &str, time: QueryTime) -> Result<QueryTree, ParseError> {
    nesting::statement_tree(sql, time).map_err(ParseError::from)
}

/// The output name of the one item of a scalar subquery written without alias (SQN-2.5).
pub(crate) const SCALAR_SUBQUERY_VALUE: &str = "menura.value";

/// What the nesting layer tells the block parser about the block it reads.
struct BlockContext<'context> {
    /// The qualifier of the references that stand for scalar subqueries (SQN-2.5).
    subqueries: &'context str,
    /// Whether the block is the block of a nested query (SQN-1.2).
    nested: bool,
    /// For a scalar subquery: the exposed names of the containing block, after the upper-case
    /// mapping (SQN-2.6).
    outer: Option<&'context [String]>,
    /// Whether the output names of the block are used: not for an operand of a set operation
    /// after the first, whose items need no alias (SQN-5.2).
    named: bool,
}

/// A block after the second pass.
struct CheckedBlock {
    /// Its tree, without nesting.
    tree: QueryTree,
    /// Its `HAVING` condition (SQN-4.3).
    having: Option<QueryFilter>,
    /// The `AGG(…)` expressions of `ORDER BY` that no item returns (SQN-4.2).
    hidden: Vec<QueryMetric>,
    /// The `ORDER BY` items of an unaggregated block that no item returns (SQN-4.9).
    hidden_dimensions: Vec<QueryDimension>,
    /// For a scalar subquery, its correlations (SQN-2.6).
    correlations: Vec<Correlation>,
    /// Whether it is aggregated (SQN-1.3).
    aggregated: bool,
    /// Whether it is `SELECT DISTINCT` (SQN-5.4).
    distinct: bool,
    /// The window functions of its `SELECT` items (SQN-6).
    windows: Vec<QueryWindow>,
    /// The comparison keys of the items `GROUP BY` lists, and the qualifiers keys remove.
    grouped: nesting::GroupedKeys,
}

/// The second pass, in the order of E1-4.11 steps 2 to 7 with step 3a of SQJ-2.8 and step 5a of
/// SQN-2.8, then the tree.
fn checked_tree(
    sql: &str,
    tokens: &[Token],
    mut written: WrittenQuery,
    context: &BlockContext<'_>,
    time: QueryTime,
) -> Result<CheckedBlock, Failure> {
    let names = exposed_names(&written.from);
    let joined = names.as_deref();
    let qualifiers = removed_qualifiers(&written.from);
    let key = |expression: &SqlExpression| comparison_key(sql, tokens, expression, &qualifiers);
    let (mut items, aggregated) = block_items(sql, &mut written, joined, &key, context)?;
    let joins = query_joins(sql, &written.from.joins)?;
    let own = names.clone().unwrap_or_else(|| qualifiers.clone());
    let (filters, correlations) = match &written.filter {
        Some(filter) => nesting::where_filter(sql, filter, joined.is_some(), &own, context)?,
        None => (None, Vec::new()),
    };
    let grouping = block_grouping(sql, &written.grouping, &mut items, &key, aggregated)?;
    let calls = grouping_calls_of_items(sql, tokens, &items, &key)?;
    let grouped = nesting::GroupedKeys::of(&items, qualifiers.clone());
    let shape = (aggregated, joined.is_some());
    let (having, windows) = having_and_windows(sql, &mut written, &grouped, shape, context)?;
    let block = nesting::OrderedBlock::new(aggregated, joined.is_some(), written.distinct);
    let ordering = nesting::ordering(sql, &written.order, &items, &key, block)?;
    let limit = checked_limit(
        sql,
        tokens,
        written.limit,
        context.nested && ordering.terms.is_empty(),
    )?;
    let parts = QueryTreeParts {
        filters: filters.into_iter().collect(),
        order: ordering.terms,
        limit,
        joins,
        grouping,
        ..QueryTreeParts::default()
    };
    let tree = QueryTree::in_select_order(
        written.from.relation,
        tree::columns(sql, &items, calls)?,
        time,
        parts,
    );
    Ok(CheckedBlock {
        tree,
        having,
        hidden: ordering.hidden,
        hidden_dimensions: ordering.hidden_dimensions,
        correlations,
        aggregated,
        distinct: written.distinct,
        windows,
        grouped,
    })
}

/// The `HAVING` condition of `written` (SQN-4.3) and its window functions (SQN-6.2), both
/// taken from it, in a block that is aggregated and has a join as `(aggregated, joined)` say.
fn having_and_windows(
    sql: &str,
    written: &mut WrittenQuery,
    grouped: &nesting::GroupedKeys,
    (aggregated, joined): (bool, bool),
    context: &BlockContext<'_>,
) -> Result<(Option<QueryFilter>, Vec<QueryWindow>), Failure> {
    let scope = nesting::WindowScope {
        grouped: aggregated.then_some(grouped),
        joined,
        subqueries: context.subqueries,
    };
    let having = written
        .having
        .take()
        .map(|having| nesting::having_filter(sql, &having, grouped, scope.subqueries))
        .transpose()?;
    let windows = nesting::checked_windows(sql, std::mem::take(&mut written.windows), &scope)?;
    Ok((having, windows))
}

/// The grouping sets of the tree of an aggregated block, `GROUP BY` checked against `items`
/// (E1-4.11 step 5, SQG-4.1); none for an unaggregated block, which has no `GROUP BY` (SQN-1.3).
fn block_grouping(
    sql: &str,
    grouping: &Grouping,
    items: &mut [CheckedItem],
    key: &dyn Fn(&SqlExpression) -> Option<menura_model::expression::Expression>,
    aggregated: bool,
) -> Result<Option<GroupingSets>, Failure> {
    if !aggregated {
        resolve_constants(items, |_| true);
        return Ok(None);
    }
    let checked = check_grouping(sql, grouping, items, key)?;
    resolve_constants(items, |position| {
        checked
            .sets
            .iter()
            .any(|set| set.keys().contains(&position))
    });
    Ok(checked.into_tree_sets(items))
}

/// The checked `SELECT` items of `written`, taken from it, and whether the block is aggregated
/// (SQN-1.3): it has `GROUP BY`, `HAVING` or an `AGG(…)` item.
fn block_items(
    sql: &str,
    written: &mut WrittenQuery,
    joined: Option<&[String]>,
    key: &dyn Fn(&SqlExpression) -> Option<menura_model::expression::Expression>,
    context: &BlockContext<'_>,
) -> Result<(Vec<CheckedItem>, bool), Failure> {
    let aggregated = written.grouping != Grouping::None
        || written.having.is_some()
        || written.items.iter().any(nesting::has_metric_aggregate)
        || nesting::windows_aggregate(&written.windows);
    let items = checked_items(
        sql,
        std::mem::take(&mut written.items),
        joined,
        key,
        context,
    )?;
    nesting::check_scalar_items(sql, &items, aggregated, context)?;
    Ok((items, aggregated))
}

/// The `LIMIT` of a block, read from the tokens `range`; `EQRY-04` when `unordered`, the block
/// being a nested query without `ORDER BY` (SQN-2.7).
fn checked_limit(
    sql: &str,
    tokens: &[Token],
    range: Option<Range<usize>>,
    unordered: bool,
) -> Result<Option<QueryLimit>, Failure> {
    let Some(range) = range else {
        return Ok(None);
    };
    let offset = clauses::next_offset(tokens, range.start, sql.len());
    let limit = limit(sql, tokens, range)?;
    if unordered {
        return Err(position::limit_without_order(sql, offset));
    }
    Ok(Some(limit))
}

/// The `SELECT` items in order (E1-4.11 step 2); `joined` holds the exposed names of a query
/// with a join. The one item of a scalar subquery needs no alias (SQN-2.5): its value has no
/// output name, so it gets the internal name `SCALAR_SUBQUERY_VALUE`. Nor does an item of an
/// operand of a set operation after the first (SQN-5.2), whose output names are never used: an
/// item that is not a field reference gets the internal name `menura.column_<position>`.
fn checked_items(
    sql: &str,
    items: Vec<SelectItem>,
    joined: Option<&[String]>,
    key: &dyn Fn(&SqlExpression) -> Option<menura_model::expression::Expression>,
    context: &BlockContext<'_>,
) -> Result<Vec<CheckedItem>, Failure> {
    items
        .into_iter()
        .enumerate()
        .map(|(position, mut item)| {
            if context.outer.is_some() && item.alias.is_none() {
                item.alias = Identifier::delimited(SCALAR_SUBQUERY_VALUE);
            }
            if !context.named
                && item.alias.is_none()
                && !matches!(
                    item.expression.tree(),
                    Ok(menura_model::expression::Expression::Reference(_))
                )
            {
                item.alias =
                    Identifier::delimited(&format!("menura.column_{}", position.saturating_add(1)));
            }
            let kind = item_kind(sql, &item, joined, Some(context.subqueries))?;
            let key = key(&item.expression);
            Ok(CheckedItem { item, kind, key })
        })
        .collect()
}

/// The qualifiers that comparison keys remove (E1-4.11): the alias and dataset name of the
/// `FROM` relation of a query without a join; none with a join, whose references name their
/// relation (SQJ-2.4).
fn removed_qualifiers(from: &WrittenFrom) -> Vec<String> {
    if !from.joins.is_empty() {
        return Vec::new();
    }
    let relation = &from.relation;
    relation
        .alias
        .iter()
        .chain([&relation.dataset])
        .map(comparison_name)
        .collect()
}

/// The exposed names of the relations of `from` after the upper-case mapping (SQJ-2.3), when it
/// has a join; `None` for a query without a join.
fn exposed_names(from: &WrittenFrom) -> Option<Vec<String>> {
    if from.joins.is_empty() {
        return None;
    }
    let name = |relation: &menura_representations::query_tree::QueryRelation| {
        normalize_unquoted_identifier(relation.alias.as_ref().unwrap_or(&relation.dataset).text())
    };
    let joined = from.joins.iter().map(|join| name(&join.relation));
    Some(
        std::iter::once(name(&from.relation))
            .chain(joined)
            .collect(),
    )
}

/// The joins of the query tree, in the order of `joins`, their `ON` conditions checked in join
/// order, which is the text order of the conditions (SQJ-2.8 step 3a, SQJ-2.14).
fn query_joins(sql: &str, joins: &[WrittenJoin]) -> Result<Vec<QueryJoin>, Failure> {
    let sides: Vec<JoinSides> = joins.iter().map(|join| join.sides.clone()).collect();
    let mut checked: Vec<Option<QueryJoin>> = vec![None; joins.len()];
    for index in join_order(&sides) {
        if let (Some(join), Some(slot)) = (joins.get(index), checked.get_mut(index)) {
            *slot = Some(query_join(sql, join)?);
        }
    }
    Ok(checked.into_iter().flatten().collect())
}

/// The join `join` of the query tree, its `ON` condition checked (SQJ-2.8 step 3a).
///
/// # Errors
///
/// The E1-4.12 failure of the condition; `EQRY-05` for an `AGG(…)` term, an aggregate
/// function, `USER_ATTRIBUTE` or an unqualified reference in it (SQJ-2.4, SQJ-2.5).
fn query_join(sql: &str, join: &WrittenJoin) -> Result<QueryJoin, Failure> {
    let condition = match &join.condition {
        Some(condition) => {
            let tree = condition.tree()?;
            if !condition.grouping_calls.is_empty() {
                return Err(outside_subset(sql, condition.start, "GROUPING (…) in ON"));
            }
            let found = contents(tree);
            if found.aggregated.metric {
                return Err(outside_subset(sql, condition.start, "AGG(…) in ON"));
            }
            if found.aggregated.raw {
                return Err(outside_subset(
                    sql,
                    condition.start,
                    "an aggregate function in ON",
                ));
            }
            if let Some(construct) = found.unsupported {
                return Err(outside_subset(sql, condition.start, construct));
            }
            check_qualified(sql, condition, tree)?;
            Some(QueryJoinCondition {
                expression: tree.clone(),
                origin: location(sql, condition.start),
                literal_origins: literal_origins(sql, condition),
            })
        }
        None => None,
    };
    Ok(QueryJoin {
        kind: join.kind,
        relation: join.relation.clone(),
        condition,
        using: join.using.clone(),
        sides: join.sides.clone(),
    })
}

/// Where each located literal (E0F-3.1, E0F-12.4) of `expression` is written.
fn literal_origins(
    sql: &str,
    expression: &SqlExpression,
) -> Vec<menura_representations::origin::QueryLocation> {
    expression
        .literal_offsets
        .iter()
        .map(|offset| location(sql, *offset))
        .collect()
}

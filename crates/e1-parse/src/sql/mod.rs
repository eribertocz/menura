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
mod expression;
mod from;
mod grouping;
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

use std::ops::Range;

use menura_contracts::normalize_unquoted_identifier;
use menura_model::expression::Identifier;
use menura_representations::query_tree::{
    Correlation, QueryFilter, QueryJoin, QueryJoinCondition, QueryLimit, QueryMetric, QueryTree,
    QueryTreeParts,
};
use menura_representations::time::QueryTime;

use crate::error::ParseError;
use clauses::{Clause, ClauseKeyword, items, scan};
use expression::{SqlExpression, comparison_key, parse_expression};
use from::{WrittenFrom, WrittenJoin, from_clause};
use grouping::{CheckedItem, GroupEntry, Grouping, check_grouping, grouping};
use items::{SelectItem, comparison_name, item_kind, select_item};
use lexer::{Token, tokenize};
use ordering::{OrderEntry, limit, order_entry};
use position::{Failure, location, outside_subset, unparsable};
use qualified::check_qualified;
use shape::contents;

/// The statement as written, after the first pass.
struct WrittenQuery {
    items: Vec<SelectItem>,
    from: WrittenFrom,
    filter: Option<SqlExpression>,
    grouping: Grouping,
    having: Option<SqlExpression>,
    order: Vec<OrderEntry>,
    limit: Option<Range<usize>>,
}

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

/// One block after the first pass (E1-4.11 step 1): the text the block parser reads, its tokens
/// and the block as written.
struct ReadBlock {
    sql: String,
    tokens: Vec<Token>,
    written: WrittenQuery,
}

/// The first pass of the block whose text is `sql`, every byte outside it blank, read up to byte
/// `end`.
fn read_block(sql: String, end: usize) -> Result<ReadBlock, Failure> {
    let (tokens, _) = tokenize(&sql);
    let mut written = written_query(&sql, &tokens, end, None)?;
    if !written.from.joins.is_empty() {
        for expression in written.expressions_mut() {
            expression.join_query(&sql);
        }
    }
    Ok(ReadBlock {
        sql,
        tokens,
        written,
    })
}

impl WrittenQuery {
    /// Every expression of the statement.
    fn expressions_mut(&mut self) -> Vec<&mut SqlExpression> {
        let mut expressions: Vec<&mut SqlExpression> = self
            .items
            .iter_mut()
            .map(|item| &mut item.expression)
            .collect();
        expressions.extend(
            self.from
                .joins
                .iter_mut()
                .filter_map(|join| join.condition.as_mut()),
        );
        expressions.extend(self.filter.as_mut());
        expressions.extend(self.having.as_mut());
        if let Grouping::Entries(entries) = &mut self.grouping {
            expressions.extend(entries.iter_mut().filter_map(|entry| match entry {
                GroupEntry::Expression(expression) => Some(expression),
                GroupEntry::Position { .. } => None,
            }));
        }
        expressions.extend(self.order.iter_mut().filter_map(OrderEntry::expression_mut));
        expressions
    }
}

/// The output name of the one item of a scalar subquery written without alias (SQN-2.5).
pub(crate) const SCALAR_SUBQUERY_VALUE: &str = "menura.value";

/// What the nesting layer tells the block parser about the block it reads.
struct BlockContext<'context> {
    /// The qualifier of the references that stand for scalar subqueries (SQN-2.5).
    subqueries: &'context str,
    /// Whether the block is the block of a nested query (SQN-1.2).
    nested: bool,
    /// Whether a relation of its `FROM` is a CTE or a derived table.
    reads_nested: bool,
    /// For a scalar subquery: the exposed names of the containing block, after the upper-case
    /// mapping (SQN-2.6).
    outer: Option<&'context [String]>,
}

/// A block after the second pass.
struct CheckedBlock {
    /// Its tree, without nesting.
    tree: QueryTree,
    /// Its `HAVING` condition (SQN-4.3).
    having: Option<QueryFilter>,
    /// The `AGG(…)` expressions of `ORDER BY` that no item returns (SQN-4.2).
    hidden: Vec<QueryMetric>,
    /// For a scalar subquery, its correlations (SQN-2.6).
    correlations: Vec<Correlation>,
    /// Whether it is aggregated (SQN-1.3).
    aggregated: bool,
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
    let (items, aggregated) = block_items(sql, &mut written, joined, &key, context)?;
    let joins = written.from.joins.iter().map(|join| query_join(sql, join));
    let joins = joins.collect::<Result<Vec<_>, _>>()?;
    let own = names.clone().unwrap_or_else(|| qualifiers.clone());
    let (filters, correlations) = match &written.filter {
        Some(filter) => nesting::where_filter(sql, filter, joined.is_some(), &own, context)?,
        None => (None, Vec::new()),
    };
    if aggregated {
        check_grouping(sql, &written.grouping, &items, &key)?;
    }
    let grouped = nesting::GroupedKeys::of(&items, qualifiers.clone());
    let having = written
        .having
        .map(|having| nesting::having_filter(sql, &having, &grouped, context.subqueries))
        .transpose()?;
    let (order, hidden) = nesting::ordering(sql, &written.order, &items, &key, aggregated)?;
    let limit = checked_limit(
        sql,
        tokens,
        written.limit,
        context.nested && order.is_empty(),
    )?;
    let parts = QueryTreeParts {
        filters: filters.into_iter().collect(),
        order,
        limit,
        joins,
        ..QueryTreeParts::default()
    };
    let tree = QueryTree::in_select_order(
        written.from.relation,
        tree::columns(sql, &items)?,
        time,
        parts,
    );
    Ok(CheckedBlock {
        tree,
        having,
        hidden,
        correlations,
        aggregated,
        grouped,
    })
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
        || written.items.iter().any(nesting::has_metric_aggregate);
    let items = checked_items(
        sql,
        std::mem::take(&mut written.items),
        joined,
        key,
        context,
    )?;
    // A top-level query that reads model relations only is aggregated, as in E1-4, until
    // queries without aggregation are specified (#1002); one that reads a nested query reaches
    // E2, where a measure column in its result is `EQRY-16` (SQN-3.4).
    let must_aggregate = aggregated || !(context.nested || context.reads_nested);
    nesting::check_aggregates(
        sql,
        &items,
        must_aggregate,
        written.having.as_ref(),
        &written.order,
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
/// output name, so it gets the internal name `SCALAR_SUBQUERY_VALUE`.
fn checked_items(
    sql: &str,
    items: Vec<SelectItem>,
    joined: Option<&[String]>,
    key: &dyn Fn(&SqlExpression) -> Option<menura_model::expression::Expression>,
    context: &BlockContext<'_>,
) -> Result<Vec<CheckedItem>, Failure> {
    items
        .into_iter()
        .map(|mut item| {
            if context.outer.is_some() && item.alias.is_none() {
                item.alias = Identifier::delimited(SCALAR_SUBQUERY_VALUE);
            }
            let kind = item_kind(sql, &item, joined, Some(context.subqueries))?;
            let key = key(&item.expression);
            Ok(CheckedItem { item, kind, key })
        })
        .collect()
}

/// The clauses read by the first pass, each once its text has been read without failure.
#[derive(Default)]
struct Read {
    items: Option<Vec<SelectItem>>,
    from: Option<WrittenFrom>,
    filter: Option<SqlExpression>,
    grouping: Option<Grouping>,
    having: Option<SqlExpression>,
    order: Vec<OrderEntry>,
    limit: Option<Range<usize>>,
}

/// The first pass (E1-4.11 step 1): the structure, the relation and every expression. The
/// failure reported is the first in text order: `lexical`, the failures of the structure, and
/// the first failure of each clause, each where a reader going from left to right detects it.
fn written_query(
    sql: &str,
    tokens: &[Token],
    end: usize,
    lexical: Option<Failure>,
) -> Result<WrittenQuery, Failure> {
    let scanned = scan(sql, tokens, end);
    let mut failures: Vec<Failure> = lexical.into_iter().chain(scanned.failures).collect();
    let mut read = Read::default();
    for clause in &scanned.clauses {
        if let Err(failure) = read_clause(sql, tokens, clause, end, &mut read) {
            failures.push(failure);
        }
    }
    if read.from.is_none()
        && !scanned
            .clauses
            .iter()
            .any(|clause| clause.keyword == ClauseKeyword::From)
    {
        failures.push(unparsable(sql, end, "expected FROM"));
    }
    if let Some(first) = failures.into_iter().min_by_key(|failure| failure.offset) {
        return Err(first);
    }
    match (read.items, read.from) {
        (Some(items), Some(from)) => Ok(WrittenQuery {
            items,
            from,
            filter: read.filter,
            grouping: read.grouping.unwrap_or(Grouping::None),
            having: read.having,
            order: read.order,
            limit: read.limit,
        }),
        _ => Err(unparsable(sql, end, "expected SELECT and FROM")),
    }
}

/// Reads one clause into `read`.
fn read_clause(
    sql: &str,
    tokens: &[Token],
    clause: &Clause,
    end: usize,
    read: &mut Read,
) -> Result<(), Failure> {
    match clause.keyword {
        ClauseKeyword::Select => {
            read.items = Some(
                items(sql, tokens, clause, end)?
                    .into_iter()
                    .map(|range| select_item(sql, tokens, range, end))
                    .collect::<Result<_, _>>()?,
            );
        }
        ClauseKeyword::From => read.from = Some(from_clause(sql, tokens, clause, end)?),
        ClauseKeyword::Where => {
            read.filter = Some(parse_expression(sql, tokens, clause.tokens.clone(), end)?);
        }
        ClauseKeyword::GroupBy => {
            let entries = items(sql, tokens, clause, end)?;
            read.grouping = Some(grouping(sql, tokens, Some(entries), end)?);
        }
        ClauseKeyword::Having => {
            read.having = Some(parse_expression(sql, tokens, clause.tokens.clone(), end)?);
        }
        ClauseKeyword::OrderBy => {
            read.order = items(sql, tokens, clause, end)?
                .into_iter()
                .map(|range| order_entry(sql, tokens, range, end))
                .collect::<Result<_, _>>()?;
        }
        ClauseKeyword::Limit => read.limit = Some(clause.tokens.clone()),
    }
    Ok(())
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
            let found = contents(tree);
            if found.metric_aggregate {
                return Err(outside_subset(sql, condition.start, "AGG(…) in ON"));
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

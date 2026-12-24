//! The SQL form (E1-4): the version 1 subset of Apache Ossie Layer 2, parsed into the same
//! query tree as the wide-table form (E1-5).
//!
//! The text is read in two passes, which report the first failure in the order of E1-4.11.
//! The first reads its structure: the tokens, the clauses, the relation and every expression,
//! in text order (E1-4.5, the statement-level constructs outside the subset, and E1-4.12). The
//! second checks the items clause by clause: the `SELECT` items in order (E1-4.8, `EQRY-13`),
//! at least one `AGG(…)` item (E1-4.6), `WHERE`, `GROUP BY` (E1-4.7), `ORDER BY`, then
//! `LIMIT`.

mod clauses;
mod expression;
mod from;
mod group_elements;
mod grouping;
mod grouping_calls;
mod grouping_items;
mod grouping_sets;
mod items;
mod lexer;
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
use menura_representations::query_tree::{
    JoinSides, QueryFilter, QueryJoin, QueryJoinCondition, QueryTree, QueryTreeParts, join_order,
};
use menura_representations::time::QueryTime;

use crate::error::ParseError;
use clauses::{Clause, ClauseKeyword, items, scan};
use expression::{SqlExpression, comparison_key, parse_expression};
use from::{WrittenFrom, WrittenJoin, from_clause};
use group_elements::{Grouping, grouping};
use grouping::{CheckedGrouping, CheckedItem, check_grouping};
use grouping_items::grouping_calls_of_items;
use items::{SelectItem, comparison_name, item_kind, select_item};
use lexer::{Token, tokenize};
use menura_representations::grouping::GroupingSets;
use ordering::{OrderEntry, limit, order_entry, order_item};
use position::{Failure, location, outside_subset, unparsable};
use qualified::check_qualified;
use shape::contents;

/// The statement as written, after the first pass.
struct WrittenQuery {
    items: Vec<SelectItem>,
    from: WrittenFrom,
    filter: Option<SqlExpression>,
    grouping: Grouping,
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
    let (tokens, lexical) = tokenize(sql);
    let end = lexical.map_or(sql.len(), |error| error.offset);
    let lexical = lexical.map(|error| unparsable(sql, error.offset, error.problem));
    let mut written = written_query(sql, &tokens, end, lexical)?;
    if !written.from.joins.is_empty() {
        for expression in written.expressions_mut() {
            expression.join_query(sql);
        }
    }
    checked_tree(sql, &tokens, written, time).map_err(ParseError::from)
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
        if let Grouping::Elements(elements) = &mut self.grouping {
            expressions.extend(
                elements
                    .iter_mut()
                    .flat_map(|element| element.expressions_mut()),
            );
        }
        expressions.extend(self.order.iter_mut().filter_map(OrderEntry::expression_mut));
        expressions
    }
}

/// The second pass, in the order of E1-4.11 steps 2 to 7 with step 3a of SQJ-2.8, then the
/// tree.
fn checked_tree(
    sql: &str,
    tokens: &[Token],
    written: WrittenQuery,
    time: QueryTime,
) -> Result<QueryTree, Failure> {
    let names = exposed_names(&written.from);
    let joined = names.as_deref();
    let qualifiers = removed_qualifiers(&written.from);
    let key = |expression: &SqlExpression| comparison_key(sql, tokens, expression, &qualifiers);
    let items = checked_items(sql, written.items, joined, &key)?;
    let joins = query_joins(sql, &written.from.joins)?;
    let filters = written
        .filter
        .map(|filter| query_filter(sql, &filter, joined.is_some()))
        .transpose()?;
    let grouping = check_grouping(sql, &written.grouping, &items, &key)?;
    let calls = grouping_calls_of_items(sql, tokens, &items, &key)?;
    let order = written
        .order
        .iter()
        .map(|entry| order_item(sql, entry, &items, &key))
        .collect::<Result<_, _>>()?;
    let limit = written
        .limit
        .map(|range| limit(sql, tokens, range))
        .transpose()?;
    let parts = QueryTreeParts {
        filters: filters.into_iter().collect(),
        order,
        limit,
        joins,
        grouping: grouping_sets(grouping, &items),
        ..QueryTreeParts::default()
    };
    Ok(QueryTree::in_select_order(
        written.from.relation,
        tree::columns(sql, &items, calls)?,
        time,
        parts,
    ))
}

/// The grouping sets of the query tree: those of `grouping` when `GROUP BY` has a grouping
/// element (SQG-2) or an item is a grouping item (SQG-3.3); `None` otherwise, so that a query
/// without either is compiled as E1-4 states (SQG-1).
fn grouping_sets(grouping: CheckedGrouping, items: &[CheckedItem]) -> Option<GroupingSets> {
    let has_items = items
        .iter()
        .any(|checked| checked.kind == items::ItemKind::Grouping);
    if grouping.has_elements || has_items {
        GroupingSets::new(grouping.sets)
    } else {
        None
    }
}

/// The `SELECT` items in order (E1-4.11 step 2), then E1-4.6 (step 3); `joined` holds the
/// exposed names of a query with a join.
fn checked_items(
    sql: &str,
    items: Vec<SelectItem>,
    joined: Option<&[String]>,
    key: &dyn Fn(&SqlExpression) -> Option<menura_model::expression::Expression>,
) -> Result<Vec<CheckedItem>, Failure> {
    let items = items
        .into_iter()
        .map(|item| {
            let kind = item_kind(sql, &item, joined)?;
            let key = key(&item.expression);
            Ok(CheckedItem { item, kind, key })
        })
        .collect::<Result<Vec<_>, Failure>>()?;
    if !items.iter().any(|checked| checked.kind.is_aggregated()) {
        let start = items
            .first()
            .map_or(0, |checked| checked.item.expression.start);
        return Err(outside_subset(sql, start, "a query with no AGG(…) item"));
    }
    Ok(items)
}

/// The clauses read by the first pass, each once its text has been read without failure.
#[derive(Default)]
struct Read {
    items: Option<Vec<SelectItem>>,
    from: Option<WrittenFrom>,
    filter: Option<SqlExpression>,
    grouping: Option<Grouping>,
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

/// The `WHERE` condition as a query filter: an expression over fields of the relations; in a
/// query with a join (`joined`), every reference qualified (SQJ-2.4).
///
/// # Errors
///
/// The E1-4.12 failure of the condition; `EQRY-05` for an `AGG(…)` term, an aggregate
/// function, `USER_ATTRIBUTE`, or in a query with a join an unqualified reference.
fn query_filter(sql: &str, filter: &SqlExpression, joined: bool) -> Result<QueryFilter, Failure> {
    let tree = filter.tree()?;
    if !filter.grouping_calls.is_empty() {
        return Err(outside_subset(sql, filter.start, "GROUPING (…) in WHERE"));
    }
    let found = contents(tree);
    if found.metric_aggregate {
        return Err(outside_subset(sql, filter.start, "AGG(…) in WHERE"));
    }
    if let Some(construct) = found.unsupported {
        return Err(outside_subset(sql, filter.start, construct));
    }
    if joined {
        check_qualified(sql, filter, tree)?;
    }
    Ok(QueryFilter {
        origin: location(sql, filter.start),
        expression: tree.clone(),
        windowed_calls: Vec::new(),
        literal_origins: literal_origins(sql, filter),
    })
}

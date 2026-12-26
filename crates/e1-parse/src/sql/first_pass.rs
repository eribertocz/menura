//! The first pass of a block (E1-4.11 step 1): its structure, its relation and every
//! expression, read as written.

use std::ops::Range;

use super::clauses::{Clause, ClauseKeyword, items, scan};
use super::expression::{SqlExpression, parse_expression};
use super::from::{WrittenFrom, from_clause};
use super::group_elements::{Grouping, grouping};
use super::items::{SelectItem, select_item};
use super::lexer::{Token, tokenize};
use super::ordering::{OrderEntry, order_entry};
use super::position::{Failure, unparsable};

/// The statement as written, after the first pass.
pub(in crate::sql) struct WrittenQuery {
    /// Whether the block is `SELECT DISTINCT` (SQN-5.4).
    pub(in crate::sql) distinct: bool,
    pub(in crate::sql) items: Vec<SelectItem>,
    pub(in crate::sql) from: WrittenFrom,
    pub(in crate::sql) filter: Option<SqlExpression>,
    pub(in crate::sql) grouping: Grouping,
    pub(in crate::sql) having: Option<SqlExpression>,
    pub(in crate::sql) order: Vec<OrderEntry>,
    pub(in crate::sql) limit: Option<Range<usize>>,
    /// The window functions of its `SELECT` items, in text order (SQN-6.1).
    pub(in crate::sql) windows: Vec<super::nesting::SqlWindow>,
}

/// One block after the first pass (E1-4.11 step 1): the text the block parser reads, its tokens
/// and the block as written.
pub(in crate::sql) struct ReadBlock {
    pub(in crate::sql) sql: String,
    pub(in crate::sql) tokens: Vec<Token>,
    pub(in crate::sql) written: WrittenQuery,
}

/// The first pass of the block whose text is `sql`, every byte outside it blank, read up to byte
/// `end`.
pub(in crate::sql) fn read_block(sql: String, end: usize) -> Result<ReadBlock, Failure> {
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

/// The clauses read by the first pass, each once its text has been read without failure.
#[derive(Default)]
struct Read {
    distinct: bool,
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
            distinct: read.distinct,
            items,
            from,
            filter: read.filter,
            grouping: read.grouping.unwrap_or(Grouping::None),
            having: read.having,
            order: read.order,
            limit: read.limit,
            windows: Vec::new(),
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
            let (distinct, clause) = without_quantifier(sql, tokens, clause);
            read.distinct = distinct;
            read.items = Some(
                items(sql, tokens, &clause, end)?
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

/// The `SELECT` clause `clause` without its set quantifier, `DISTINCT` or `ALL`, and whether it
/// is `DISTINCT` (SQN-5.4); `ALL` is the default and changes nothing.
fn without_quantifier(sql: &str, tokens: &[Token], clause: &Clause) -> (bool, Clause) {
    let first = tokens.get(clause.tokens.start);
    let is_word = |word: &str| first.is_some_and(|token| token.is_keyword(sql, word));
    let distinct = is_word("DISTINCT");
    if !distinct && !is_word("ALL") {
        return (false, clause.clone());
    }
    let start = clause.tokens.start.saturating_add(1).min(clause.tokens.end);
    (
        distinct,
        Clause {
            keyword: clause.keyword,
            tokens: start..clause.tokens.end,
        },
    )
}

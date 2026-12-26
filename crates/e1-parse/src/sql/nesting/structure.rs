//! The structure of a statement with nested queries (SQN-2): its `WITH` clause, and the nested
//! queries of each query, found from the tokens alone. The statement-level constructs of SQN-1.1,
//! SQN-2.1, SQN-2.3 and SQN-2.5 are reported here, in text order (SQN-2.8 step 1).

#![expect(
    clippy::arithmetic_side_effects,
    reason = "token indexes and parenthesis depths count the tokens of one SQL text, a Vec length, \
              so adding a few tokens cannot overflow a usize; each subtraction follows the \
              comparison or length check that keeps it from going below zero"
)]

use std::ops::Range;

use menura_model::expression::Identifier;

use crate::sql::expression::name_key;
use crate::sql::lexer::Token;
use crate::sql::position::{Failure, outside_subset, unparsable};
use crate::sql::relation::identifier;

mod nested_checks;
mod set_operation;
mod windows;
mod words;

pub(super) use set_operation::SetOperationText;
pub(super) use windows::WindowText;
use words::{AGGREGATES, RELATION_ENDS};

/// The text of one query: its tokens and its nested queries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct QueryText {
    /// Its tokens, without the parentheses of a nested query.
    pub(super) tokens: Range<usize>,
    /// Its direct nested queries, in text order; none for a set operation.
    pub(super) nested: Vec<NestedText>,
    /// Its set operation, when it is one (SQN-5.1): its operands hold its nested queries.
    pub(super) operation: Option<Box<SetOperationText>>,
    /// The window functions of its `SELECT` items, in text order (SQN-6.1).
    pub(super) windows: Vec<WindowText>,
}

/// A nested query of a query: where its parentheses are, what it is, and its own text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct NestedText {
    /// What it is.
    pub(super) kind: NestedKind,
    /// The index of its `(`.
    pub(super) open: usize,
    /// The index of its `)`.
    pub(super) close: usize,
    /// Its query.
    pub(super) query: QueryText,
}

/// What a nested query is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum NestedKind {
    /// A derived table (SQN-2.3).
    Derived,
    /// A scalar subquery in the clause of the containing block (SQN-2.5).
    Scalar(Clause),
}

/// The clauses of a block where a nested query can stand.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Clause {
    /// A `SELECT` item.
    Select,
    /// `FROM`, outside an `ON` condition.
    From,
    /// An `ON` condition.
    On,
    /// `WHERE`.
    Where,
    /// `GROUP BY`.
    GroupBy,
    /// `HAVING`.
    Having,
    /// `ORDER BY`.
    OrderBy,
    /// `LIMIT`.
    Limit,
}

/// One common table expression as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct CteText {
    /// Its name.
    pub(super) name: Identifier,
    /// The offset of its name.
    pub(super) offset: usize,
    /// Its query.
    pub(super) query: QueryText,
}

/// A statement: its common table expressions and its top-level query.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct StatementText {
    /// The common table expressions, in text order.
    pub(super) ctes: Vec<CteText>,
    /// The top-level query.
    pub(super) top: QueryText,
}

/// The reader of one statement.
pub(super) struct StructureReader<'text> {
    sql: &'text str,
    tokens: &'text [Token],
    /// The offset where a reader stops reading the text.
    end: usize,
    /// The statement-level failures found so far.
    failures: Vec<Failure>,
}

/// The structure of the statement made of `tokens`, without its trailing `;`, and the
/// statement-level failures, in text order. `None` when the structure itself breaks: the
/// failures then hold why.
pub(super) fn statement(
    sql: &str,
    tokens: &[Token],
    end: usize,
) -> (Option<StatementText>, Vec<Failure>) {
    let count = match tokens.last() {
        Some(last) if last.is_symbol(';') => tokens.len() - 1,
        _ => tokens.len(),
    };
    let tokens = tokens.get(..count).unwrap_or_default();
    let mut reader = StructureReader {
        sql,
        tokens,
        end,
        failures: Vec::new(),
    };
    let statement = reader.statement();
    let mut failures = reader.failures;
    if let Err(failure) = &statement {
        failures.push(failure.clone());
    }
    failures.sort_by_key(|failure| failure.offset);
    (statement.ok(), failures)
}

impl StructureReader<'_> {
    fn token(&self, index: usize) -> Option<&Token> {
        self.tokens.get(index)
    }

    fn offset(&self, index: usize) -> usize {
        self.token(index).map_or(self.end, |token| token.start)
    }

    fn is_word(&self, index: usize, word: &str) -> bool {
        self.token(index)
            .is_some_and(|token| token.is_keyword(self.sql, word))
    }

    fn is_symbol(&self, index: usize, symbol: char) -> bool {
        self.token(index)
            .is_some_and(|token| token.is_symbol(symbol))
    }

    /// The `WITH` clause, when the statement starts with one, then the top-level query.
    fn statement(&mut self) -> Result<StatementText, Failure> {
        let mut ctes = Vec::new();
        let mut index = 0;
        if self.is_word(0, "WITH") {
            index = 1;
            if self.is_word(index, "RECURSIVE") {
                return Err(outside_subset(
                    self.sql,
                    self.offset(index),
                    "WITH RECURSIVE",
                ));
            }
            loop {
                let (cte, next) = self.cte(index, &ctes)?;
                ctes.push(cte);
                index = next;
                if self.is_symbol(index, ',') {
                    index += 1;
                } else {
                    break;
                }
            }
        }
        let top = self.query(index..self.tokens.len());
        Ok(StatementText { ctes, top })
    }

    /// The common table expression that starts at token `index`, after `before`, and the index
    /// after its `)`.
    fn cte(&mut self, index: usize, before: &[CteText]) -> Result<(CteText, usize), Failure> {
        let offset = self.offset(index);
        let name = self
            .token(index)
            .and_then(|token| identifier(self.sql, token))
            .ok_or_else(|| unparsable(self.sql, offset, "expected the name of a CTE"))?;
        if self.is_symbol(index + 1, '(') {
            return Err(outside_subset(
                self.sql,
                self.offset(index + 1),
                "a column list after a CTE name",
            ));
        }
        if !self.is_word(index + 1, "AS") {
            return Err(unparsable(self.sql, self.offset(index + 1), "expected AS"));
        }
        if !self.is_symbol(index + 2, '(') {
            return Err(unparsable(self.sql, self.offset(index + 2), "expected `(`"));
        }
        let open = index + 2;
        let close = self.closing(open)?;
        let key = self.key(index);
        if before.iter().any(|cte| name_key_of(&cte.name) == key) {
            self.failures.push(outside_subset(
                self.sql,
                offset,
                &format!("a second CTE named `{}`", name.text()),
            ));
        }
        if !self.is_word(open + 1, "SELECT") && !self.is_symbol(open + 1, '(') {
            return Err(outside_subset(
                self.sql,
                self.offset(open + 1),
                "a CTE whose body is not a SELECT query",
            ));
        }
        let query = self.query(open + 1..close);
        Ok((
            CteText {
                name,
                offset,
                query,
            },
            close + 1,
        ))
    }

    /// The name at token `index` as E0D-1.1 compares it.
    fn key(&self, index: usize) -> String {
        self.token(index)
            .map(|token| name_key(self.sql, token))
            .unwrap_or_default()
    }

    /// The index of the `)` that closes the `(` at `open`.
    fn closing(&self, open: usize) -> Result<usize, Failure> {
        let mut depth = 0_usize;
        let mut index = open;
        while let Some(token) = self.token(index) {
            if token.is_symbol('(') {
                depth += 1;
            } else if token.is_symbol(')') {
                depth = depth.saturating_sub(1);
                if depth == 0 {
                    return Ok(index);
                }
            }
            index += 1;
        }
        Err(unparsable(self.sql, self.end, "a `(` is never closed"))
    }

    /// The nested query whose `(` is the token `open`, in `clause` of the query that ends before
    /// the token `end`, pushed to `nested` when its position allows one; its closing token, or
    /// `None` with a failure when it is never closed.
    fn nested_query(
        &mut self,
        open: usize,
        end: usize,
        clause: Clause,
        enclosing: &[Option<usize>],
        nested: &mut Vec<NestedText>,
    ) -> Option<usize> {
        let close = match self.closing(open) {
            Ok(close) if close < end => close,
            _ => {
                self.failures
                    .push(unparsable(self.sql, self.end, "a `(` is never closed"));
                return None;
            }
        };
        if let Some(kind) = self.nested_kind(open, clause, enclosing) {
            self.check_nested(kind, open, close);
            let query = self.query(open + 1..close);
            nested.push(NestedText {
                kind,
                open,
                close,
                query,
            });
        }
        Some(close)
    }

    /// The query made of the tokens `range`, its nested queries found and checked.
    fn query(&mut self, range: Range<usize>) -> QueryText {
        if let Some(operation) = self.set_operation(range.clone()) {
            return operation;
        }
        let mut nested = Vec::new();
        let mut windows = Vec::new();
        let mut clause = Clause::Select;
        // The word before each open parenthesis of the query, innermost last, and where it is.
        let mut enclosing: Vec<Option<usize>> = Vec::new();
        let mut opens: Vec<usize> = Vec::new();
        let mut closed = None;
        let mut index = range.start;
        while index < range.end {
            let Some(token) = self.token(index) else {
                break;
            };
            if token.is_symbol('(') {
                if self.is_word(index + 1, "SELECT") {
                    let Some(close) =
                        self.nested_query(index, range.end, clause, &enclosing, &mut nested)
                    else {
                        break;
                    };
                    index = close + 1;
                    continue;
                }
                self.check_inner_with(index);
                enclosing.push(index.checked_sub(1));
                opens.push(index);
            } else if token.is_symbol(')') {
                enclosing.pop();
                closed = opens.pop().map(|open| (open, index));
            } else if token.is_keyword(self.sql, "OVER")
                && let Some(end) =
                    self.window_at(index, closed, clause, (&enclosing, &nested), &mut windows)
            {
                index = end + 1;
                continue;
            } else if enclosing.is_empty() {
                clause = self.clause_at(index, clause);
            }
            index += 1;
        }
        QueryText {
            tokens: range,
            nested,
            operation: None,
            windows,
        }
    }

    /// Records `WITH` after the `(` at `index`, anywhere but at the start of the query.
    fn check_inner_with(&mut self, index: usize) {
        if self.is_word(index + 1, "WITH") {
            self.failures.push(outside_subset(
                self.sql,
                self.offset(index + 1),
                "a WITH clause anywhere but at the start of the query",
            ));
        }
    }

    /// The clause that the token at `index`, at depth 0 of its query, starts or continues,
    /// after `clause`.
    fn clause_at(&self, index: usize, clause: Clause) -> Clause {
        let starts = [
            ("SELECT", Clause::Select),
            ("FROM", Clause::From),
            ("WHERE", Clause::Where),
            ("HAVING", Clause::Having),
            ("LIMIT", Clause::Limit),
        ];
        if let Some(&(_, next)) = starts.iter().find(|(word, _)| self.is_word(index, word)) {
            return next;
        }
        if self.is_word(index, "GROUP") && self.is_word(index + 1, "BY") {
            return Clause::GroupBy;
        }
        if self.is_word(index, "ORDER") && self.is_word(index + 1, "BY") {
            return Clause::OrderBy;
        }
        match clause {
            Clause::From | Clause::On if self.is_word(index, "ON") => Clause::On,
            Clause::On if self.is_word(index, "JOIN") => Clause::From,
            other => other,
        }
    }
}

/// The name `name` as E0D-1.1 compares it.
pub(super) fn name_key_of(name: &Identifier) -> String {
    crate::sql::items::comparison_name(name)
}

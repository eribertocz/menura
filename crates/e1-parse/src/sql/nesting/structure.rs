//! The structure of a statement with nested queries (SQN-2): its `WITH` clause, and the nested
//! queries of each query, found from the tokens alone. The statement-level constructs of SQN-1.1,
//! SQN-2.1, SQN-2.3 and SQN-2.5 are reported here, in text order (SQN-2.8 step 1).

use std::ops::Range;

use menura_model::expression::Identifier;

use crate::sql::expression::name_key;
use crate::sql::lexer::Token;
use crate::sql::position::{Failure, outside_subset, unparsable};
use crate::sql::relation::identifier;

/// The text of one query: its tokens and its nested queries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct QueryText {
    /// Its tokens, without the parentheses of a nested query.
    pub(super) tokens: Range<usize>,
    /// Its direct nested queries, in text order.
    pub(super) nested: Vec<NestedText>,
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

/// Aggregate function names whose argument cannot be a scalar subquery (SQN-2.5).
const AGGREGATES: [&str; 22] = [
    "AGG",
    "MEASURE",
    "SUM",
    "COUNT",
    "AVG",
    "MIN",
    "MAX",
    "MEDIAN",
    "MODE",
    "STDDEV",
    "STDDEV_POP",
    "STDDEV_SAMP",
    "VARIANCE",
    "VAR_POP",
    "VAR_SAMP",
    "PERCENTILE_CONT",
    "PERCENTILE_DISC",
    "ANY_VALUE",
    "COUNT_DISTINCT",
    "STRING_AGG",
    "LISTAGG",
    "ARRAY_AGG",
];

/// Words that end a relation, and so are never the alias of a derived table.
const RELATION_ENDS: [&str; 18] = [
    "JOIN",
    "INNER",
    "LEFT",
    "RIGHT",
    "FULL",
    "CROSS",
    "OUTER",
    "NATURAL",
    "ON",
    "USING",
    "WHERE",
    "GROUP",
    "HAVING",
    "ORDER",
    "LIMIT",
    "UNION",
    "INTERSECT",
    "EXCEPT",
];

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
        if !self.is_word(open + 1, "SELECT") {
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
        let mut nested = Vec::new();
        let mut clause = Clause::Select;
        // The word before each open parenthesis of the query, innermost last.
        let mut enclosing: Vec<Option<usize>> = Vec::new();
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
                if self.is_word(index + 1, "WITH") {
                    self.failures.push(outside_subset(
                        self.sql,
                        self.offset(index + 1),
                        "a WITH clause anywhere but at the start of the query",
                    ));
                }
                enclosing.push(index.checked_sub(1));
            } else if token.is_symbol(')') {
                enclosing.pop();
            } else if enclosing.is_empty() {
                clause = self.clause_at(index, clause);
            }
            index += 1;
        }
        QueryText {
            tokens: range,
            nested,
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

    /// What the nested query whose `(` is at `open` is, in `clause`, inside the parentheses
    /// opened after the words `enclosing`; `None`, with its failure recorded, for a nested query
    /// where none can stand (SQN-1.1, SQN-2.5).
    fn nested_kind(
        &mut self,
        open: usize,
        clause: Clause,
        enclosing: &[Option<usize>],
    ) -> Option<NestedKind> {
        let before = open.checked_sub(1);
        let word_before = |word: &str| before.is_some_and(|index| self.is_word(index, word));
        if word_before("FROM") || word_before("JOIN") {
            return Some(NestedKind::Derived);
        }
        let construct = if word_before("IN") {
            Some("[NOT] IN (subquery)")
        } else if word_before("EXISTS") {
            Some("[NOT] EXISTS")
        } else if word_before("ANY") || word_before("SOME") || word_before("ALL") {
            Some("a comparison with ANY, SOME or ALL over a subquery")
        } else if word_before("LATERAL") {
            Some("LATERAL")
        } else {
            None
        };
        let in_aggregate = enclosing.iter().any(|word| {
            word.is_some_and(|index| {
                AGGREGATES.iter().any(|name| self.is_word(index, name))
                    || self.is_word(index, "OVER")
            })
        });
        let construct = construct.or(match clause {
            _ if in_aggregate => {
                Some("a subquery in the argument of an aggregate function or in a window")
            }
            Clause::Select | Clause::Where | Clause::Having => None,
            Clause::From => Some("a subquery in FROM that is not a derived table"),
            Clause::On => Some("a subquery in ON"),
            Clause::GroupBy => Some("a subquery in GROUP BY"),
            Clause::OrderBy => Some("a subquery in ORDER BY"),
            Clause::Limit => Some("a subquery in LIMIT"),
        });
        match construct {
            Some(construct) => {
                self.failures
                    .push(outside_subset(self.sql, self.offset(open), construct));
                None
            }
            None => Some(NestedKind::Scalar(clause)),
        }
    }

    /// Records the statement-level failures of the nested query of `kind` whose parentheses
    /// are at `open` and `close`: a derived table without alias (SQN-2.3), a scalar subquery
    /// of another shape (SQN-2.5).
    fn check_nested(&mut self, kind: NestedKind, open: usize, close: usize) {
        match kind {
            NestedKind::Derived => {
                let alias = if self.is_word(close + 1, "AS") {
                    close + 2
                } else {
                    close + 1
                };
                let named = self
                    .token(alias)
                    .and_then(|token| identifier(self.sql, token))
                    .is_some()
                    && !RELATION_ENDS.iter().any(|word| self.is_word(alias, word));
                if !named {
                    self.failures.push(outside_subset(
                        self.sql,
                        self.offset(open),
                        "a derived table without alias",
                    ));
                }
            }
            NestedKind::Scalar(_) => self.check_scalar_shape(open + 1..close),
        }
    }

    /// Records the first construct, at depth 0 of the scalar subquery made of the tokens
    /// `range`, that SQN-2.5 does not allow.
    fn check_scalar_shape(&mut self, range: Range<usize>) {
        let mut depth = 0_usize;
        for index in range {
            let Some(token) = self.token(index) else {
                break;
            };
            if token.is_symbol('(') {
                depth += 1;
                continue;
            }
            if token.is_symbol(')') {
                depth = depth.saturating_sub(1);
                continue;
            }
            if depth > 0 {
                continue;
            }
            let construct = if self.is_word(index, "GROUP") && self.is_word(index + 1, "BY") {
                Some("a scalar subquery with GROUP BY")
            } else if self.is_word(index, "HAVING") {
                Some("a scalar subquery with HAVING")
            } else if self.is_word(index, "ORDER") && self.is_word(index + 1, "BY") {
                Some("a scalar subquery with ORDER BY")
            } else if self.is_word(index, "LIMIT") {
                Some("a scalar subquery with LIMIT")
            } else if self.is_word(index, "DISTINCT")
                && index
                    .checked_sub(1)
                    .is_some_and(|before| self.is_word(before, "SELECT"))
            {
                Some("a scalar subquery with DISTINCT")
            } else {
                None
            };
            if let Some(construct) = construct {
                self.failures
                    .push(outside_subset(self.sql, token.start, construct));
                return;
            }
        }
    }
}

/// The name `name` as E0D-1.1 compares it.
pub(super) fn name_key_of(name: &Identifier) -> String {
    crate::sql::items::comparison_name(name)
}

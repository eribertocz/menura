//! The `FROM` clause: one relation, then the joins of SQJ-2, read left to right (SQJ-2.1).
//! Each construct of SQJ-2.2 and the second of two equal exposed names (SQJ-2.3) is reported
//! where a reader going from left to right meets it (SQJ-2.8).

use menura_representations::query_tree::{QueryRelation, RelationJoinKind};

use super::clauses::{Clause, next_offset};
use super::expression::{SqlExpression, parse_expression};
use super::lexer::Token;
use super::position::{Failure, outside_subset, unparsable};
use super::relation::{WrittenRelation, dotted_length, written_relation};

/// The `FROM` clause as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct WrittenFrom {
    /// The first relation.
    pub(super) relation: QueryRelation,
    /// The joins, in text order.
    pub(super) joins: Vec<WrittenJoin>,
    /// For each relation, in text order, the offset of its first byte when its name has one
    /// part (SQN-2.2); `None` for a model relation.
    pub(super) one_part: Vec<Option<usize>>,
}

/// One join as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct WrittenJoin {
    /// Its kind.
    pub(super) kind: RelationJoinKind,
    /// The relation it names.
    pub(super) relation: QueryRelation,
    /// Its `ON` condition; `None` for `CROSS JOIN`.
    pub(super) condition: Option<SqlExpression>,
}

/// Join keywords that SQJ-2.2 places outside the subset.
const OTHER_JOINS: [&str; 4] = ["SEMI", "ANTI", "ASOF", "POSITIONAL"];

/// The reader of one `FROM` clause.
struct FromReader<'text> {
    sql: &'text str,
    tokens: &'text [Token],
    /// The token range of the clause body.
    start: usize,
    stop: usize,
    /// The offset where the clause ends.
    after: usize,
    /// The offset where the text ends for a reader.
    end: usize,
    /// The exposed names read so far, after the upper-case mapping.
    names: Vec<String>,
    /// For each relation read so far, the offset of a name of one part.
    one_part: Vec<Option<usize>>,
}

/// Reads the `FROM` clause `clause` of `tokens`; the text is read up to byte `end`.
///
/// # Errors
///
/// `EQRY-05` for the first construct outside the subset in text order: a relation that is not
/// `<model>.<dataset>` or is parenthesized, a construct of SQJ-2.2, the second of two equal
/// exposed names (SQJ-2.3), or a text that does not parse, an `ON` condition included.
pub(super) fn from_clause(
    sql: &str,
    tokens: &[Token],
    clause: &Clause,
    end: usize,
) -> Result<WrittenFrom, Failure> {
    let mut reader = FromReader {
        sql,
        tokens,
        start: clause.tokens.start,
        stop: clause.tokens.end,
        after: next_offset(tokens, clause.tokens.end, end),
        end,
        names: Vec::new(),
        one_part: Vec::new(),
    };
    reader.read()
}

impl FromReader<'_> {
    fn token(&self, index: usize) -> Option<&Token> {
        (index < self.stop)
            .then(|| self.tokens.get(index))
            .flatten()
    }

    fn offset(&self, index: usize) -> usize {
        self.token(index).map_or(self.after, |token| token.start)
    }

    fn is_word(&self, index: usize, word: &str) -> bool {
        self.token(index)
            .is_some_and(|token| token.is_keyword(self.sql, word))
    }

    fn outside(&self, index: usize, construct: &str) -> Failure {
        outside_subset(self.sql, self.offset(index), construct)
    }

    fn read(&mut self) -> Result<WrittenFrom, Failure> {
        if self
            .token(self.start)
            .is_some_and(|token| token.is_symbol('('))
        {
            return Err(self.outside(self.start, "a parenthesized relation in FROM"));
        }
        let (first, mut index) = self.relation(self.start)?;
        let mut joins = Vec::new();
        while index < self.stop {
            let (join, next) = self.join(index)?;
            joins.push(join);
            index = next;
        }
        Ok(WrittenFrom {
            relation: first,
            joins,
            one_part: std::mem::take(&mut self.one_part),
        })
    }

    /// The relation at token `index`, checked against the exposed names before it, and the
    /// index after it.
    fn relation(&mut self, index: usize) -> Result<(QueryRelation, usize), Failure> {
        let slice = self.tokens.get(index..self.stop).unwrap_or_default();
        let written: WrittenRelation = written_relation(self.sql, slice, self.after)?;
        let name = written.exposed_name();
        if self.names.contains(&name) {
            return Err(outside_subset(
                self.sql,
                written.name_offset,
                &format!("a second relation with the exposed name `{name}`"),
            ));
        }
        self.names.push(name);
        self.one_part
            .push(written.one_part.then(|| self.offset(index)));
        Ok((written.relation, index + written.length))
    }

    /// The join that starts at token `index`, and the index after it.
    fn join(&mut self, index: usize) -> Result<(WrittenJoin, usize), Failure> {
        let (kind, after_keyword) = self.join_kind(index)?;
        let target = after_keyword;
        self.check_target(target)?;
        let (relation, after_relation) = self.relation(target)?;
        if kind == RelationJoinKind::Cross {
            if self.is_word(after_relation, "ON") {
                return Err(self.outside(after_relation, "CROSS JOIN with ON"));
            }
            let join = WrittenJoin {
                kind,
                relation,
                condition: None,
            };
            return Ok((join, after_relation));
        }
        if self.is_word(after_relation, "USING") {
            return Err(self.outside(after_relation, "USING"));
        }
        if !self.is_word(after_relation, "ON") {
            return Err(self.outside(after_relation, "a JOIN without ON"));
        }
        let condition_start = after_relation + 1;
        let condition_end = self.condition_end(condition_start);
        let condition = parse_expression(
            self.sql,
            self.tokens,
            condition_start..condition_end,
            self.end,
        )?;
        let join = WrittenJoin {
            kind,
            relation,
            condition: Some(condition),
        };
        Ok((join, condition_end))
    }

    /// `EQRY-05` unless a relation of SQJ-2 starts at token `index`.
    fn check_target(&self, index: usize) -> Result<(), Failure> {
        if self.token(index).is_some_and(|token| token.is_symbol('(')) {
            return Err(self.outside(index, "a parenthesized join"));
        }
        if self.is_word(index, "LATERAL") {
            return Err(self.outside(index, "LATERAL"));
        }
        let slice = self.tokens.get(index..self.stop).unwrap_or_default();
        let length = dotted_length(self.sql, slice);
        if length > 0 && slice.get(length).is_some_and(|token| token.is_symbol('(')) {
            return Err(self.outside(index, "a join to something other than a relation"));
        }
        Ok(())
    }

    /// The kind of the join whose keywords start at token `index`, and the index after them.
    fn join_kind(&self, index: usize) -> Result<(RelationJoinKind, usize), Failure> {
        let token = self.token(index);
        if token.is_some_and(|token| token.is_symbol(',')) {
            return Err(self.outside(index, "relations separated by commas"));
        }
        if self.is_word(index, "NATURAL") {
            return Err(self.outside(index, "NATURAL"));
        }
        if let Some(word) = self.other_join(index) {
            return Err(self.outside(index, &format!("{word} JOIN")));
        }
        let (kind, mut next) = if self.is_word(index, "JOIN") {
            return Ok((RelationJoinKind::Inner, index + 1));
        } else if self.is_word(index, "INNER") {
            (RelationJoinKind::Inner, index + 1)
        } else if self.is_word(index, "CROSS") {
            (RelationJoinKind::Cross, index + 1)
        } else if self.is_word(index, "LEFT") {
            (RelationJoinKind::Left, index + 1)
        } else if self.is_word(index, "RIGHT") {
            (RelationJoinKind::Right, index + 1)
        } else if self.is_word(index, "FULL") {
            (RelationJoinKind::Full, index + 1)
        } else {
            return Err(unparsable(
                self.sql,
                self.offset(index),
                "expected the end of FROM",
            ));
        };
        if let Some(word) = self.other_join(next) {
            return Err(self.outside(next, &format!("{word} JOIN")));
        }
        let outer = matches!(
            kind,
            RelationJoinKind::Left | RelationJoinKind::Right | RelationJoinKind::Full
        );
        if outer && self.is_word(next, "OUTER") {
            next += 1;
        }
        if !self.is_word(next, "JOIN") {
            return Err(unparsable(self.sql, self.offset(next), "expected JOIN"));
        }
        Ok((kind, next + 1))
    }

    /// The keyword of SQJ-2.2 at token `index` that names another join, such as `SEMI`.
    fn other_join(&self, index: usize) -> Option<&'static str> {
        OTHER_JOINS
            .iter()
            .find(|word| self.is_word(index, word))
            .copied()
    }

    /// The index where the `ON` condition that starts at `start` ends: the next join, comma or
    /// construct of SQJ-2.2 at parenthesis depth 0, or the end of the clause.
    fn condition_end(&self, start: usize) -> usize {
        let mut depth = 0_usize;
        let mut index = start;
        while let Some(token) = self.token(index) {
            if token.is_symbol('(') {
                depth += 1;
            } else if token.is_symbol(')') {
                depth = depth.saturating_sub(1);
            } else if depth == 0 && self.starts_join(index) {
                return index;
            }
            index += 1;
        }
        self.stop
    }

    /// Whether a join, a comma or a construct of SQJ-2.2 starts at token `index`.
    fn starts_join(&self, index: usize) -> bool {
        let Some(token) = self.token(index) else {
            return false;
        };
        if token.is_symbol(',') || self.is_word(index, "JOIN") || self.is_word(index, "NATURAL") {
            return true;
        }
        let next_is_join = |words: &[&str]| words.iter().any(|word| self.is_word(index + 1, word));
        if ["INNER", "CROSS"]
            .iter()
            .any(|word| self.is_word(index, word))
        {
            return next_is_join(&["JOIN"]);
        }
        if ["LEFT", "RIGHT", "FULL"]
            .iter()
            .any(|word| self.is_word(index, word))
        {
            return next_is_join(&["JOIN", "OUTER", "SEMI", "ANTI", "ASOF"]);
        }
        self.other_join(index).is_some() && next_is_join(&["JOIN"])
    }
}

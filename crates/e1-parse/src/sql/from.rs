//! The `FROM` clause: its items separated by commas (SQJ-2.10), each a relation or a
//! parenthesized `from_item` (SQJ-2.11) followed by the joins of SQJ-2, read left to right
//! (SQJ-2.1). Each construct outside the subset (SQJ-2.2, SQJ-2.12, SQJ-2.13, SQJ-2.15) and the
//! second of two equal exposed names (SQJ-2.3) is reported where a reader going from left to
//! right meets it (SQJ-2.8).

#![expect(
    clippy::arithmetic_side_effects,
    reason = "token indexes and parenthesis depths count the tokens of one SQL text, a Vec length, \
              so adding a few tokens cannot overflow a usize; each subtraction follows the \
              comparison or length check that keeps it from going below zero"
)]

use std::ops::Range;

use menura_representations::query_tree::{JoinSides, QueryRelation, QueryUsing, RelationJoinKind};

use super::clauses::{Clause, next_offset};
use super::expression::{SqlExpression, parse_expression};
use super::lexer::Token;
use super::position::{Failure, outside_subset, unparsable};
use super::relation::{
    WrittenRelation, dotted_length, identifier, is_relation_end, written_relation,
};
use super::using::using_list;

mod keywords;

/// The deepest nesting of parenthesized `from_item`s the parser reads: the expression depth of
/// E0F-2.2 (SQJ-2.11, E1-4.5).
const MAXIMUM_DEPTH: usize = 256;

/// The `FROM` clause as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct WrittenFrom {
    /// The first relation.
    pub(super) relation: QueryRelation,
    /// The joins, in the text order of the relations they name: the right input of the join at
    /// index i starts with the relation at position i + 1 (SQJ-2.14).
    pub(super) joins: Vec<WrittenJoin>,
    /// For each relation, in text order, the offset of its first byte when its name has one
    /// part (SQN-2.2); `None` for a model relation.
    pub(super) one_part: Vec<Option<usize>>,
}

/// One join as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct WrittenJoin {
    /// Its kind; `Cross` for the cross join of a comma.
    pub(super) kind: RelationJoinKind,
    /// The first relation of its right input.
    pub(super) relation: QueryRelation,
    /// Its `ON` condition; `None` for a cross join and a `USING` join.
    pub(super) condition: Option<SqlExpression>,
    /// Its `USING` list, when written.
    pub(super) using: Option<QueryUsing>,
    /// Its inputs (SQJ-2.14).
    pub(super) sides: JoinSides,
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
    /// The relations read so far, in text order.
    relations: Vec<QueryRelation>,
    /// The join whose right input starts with the relation at each position, when read.
    joins: Vec<Option<WrittenJoin>>,
    /// The offset of the first parenthesis that opens a `from_item`.
    parenthesis: Option<usize>,
    /// For each relation read so far, the offset of a name of one part.
    one_part: Vec<Option<usize>>,
}

/// Reads the `FROM` clause `clause` of `tokens`; the text is read up to byte `end`.
///
/// # Errors
///
/// `EQRY-05` for the first construct outside the subset in text order: a relation that is not
/// `<model>.<dataset>`, a parenthesized relation without a join, a construct of SQJ-2.2,
/// SQJ-2.12, SQJ-2.13 or SQJ-2.15, the second of two equal exposed names (SQJ-2.3), or a text
/// that does not parse, an `ON` condition included.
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
        relations: Vec::new(),
        joins: Vec::new(),
        parenthesis: None,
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

    fn is_symbol(&self, index: usize, symbol: char) -> bool {
        self.token(index)
            .is_some_and(|token| token.is_symbol(symbol))
    }

    fn outside(&self, index: usize, construct: &str) -> Failure {
        outside_subset(self.sql, self.offset(index), construct)
    }

    /// The items of `FROM`, combined left to right by the cross joins of their commas
    /// (SQJ-2.10).
    fn read(&mut self) -> Result<WrittenFrom, Failure> {
        let (first, mut index) = self.item(self.start, 0)?;
        let mut combined = first;
        while self.is_symbol(index, ',') {
            let (item, next) = self.item(index + 1, 0)?;
            let sides = JoinSides {
                left: combined.clone(),
                right: item.clone(),
                comma: true,
            };
            self.place(RelationJoinKind::Cross, sides, None, None)?;
            combined = combined.start..item.end;
            index = next;
        }
        if index < self.stop {
            return Err(unparsable(
                self.sql,
                self.offset(index),
                "expected the end of FROM",
            ));
        }
        self.written()
    }

    /// The clause as written, once every relation and join is read.
    fn written(&mut self) -> Result<WrittenFrom, Failure> {
        let mut relations = std::mem::take(&mut self.relations).into_iter();
        let first = relations
            .next()
            .ok_or_else(|| unparsable(self.sql, self.after, "expected a relation"))?;
        let joins = std::mem::take(&mut self.joins)
            .into_iter()
            .skip(1)
            .collect::<Option<Vec<WrittenJoin>>>()
            .ok_or_else(|| unparsable(self.sql, self.after, "expected a join"))?;
        if joins.is_empty()
            && let Some(parenthesis) = self.parenthesis
        {
            return Err(outside_subset(
                self.sql,
                parenthesis,
                "a parenthesized relation in FROM",
            ));
        }
        Ok(WrittenFrom {
            relation: first,
            joins,
            one_part: std::mem::take(&mut self.one_part),
        })
    }

    /// Records the join of `kind` whose inputs are `sides`.
    fn place(
        &mut self,
        kind: RelationJoinKind,
        sides: JoinSides,
        condition: Option<SqlExpression>,
        using: Option<QueryUsing>,
    ) -> Result<(), Failure> {
        let position = sides.right.start;
        let relation = self
            .relations
            .get(position)
            .cloned()
            .ok_or_else(|| unparsable(self.sql, self.after, "expected a relation"))?;
        if let Some(slot) = self.joins.get_mut(position) {
            *slot = Some(WrittenJoin {
                kind,
                relation,
                condition,
                using,
                sides,
            });
        }
        Ok(())
    }

    /// The `from_item` at token `index`, at parenthesis depth `depth`: a `primary`, then its
    /// joins. Returns the positions of its relations and the index after it.
    fn item(&mut self, index: usize, depth: usize) -> Result<(Range<usize>, usize), Failure> {
        let (first, mut next) = self.primary(index, depth)?;
        let mut item = first;
        while next < self.stop && !self.is_symbol(next, ',') && !self.is_symbol(next, ')') {
            let (kind, target) = self.join_kind(next)?;
            self.check_target(target)?;
            let (right, after_right) = self.primary(target, depth)?;
            let sides = JoinSides {
                left: item.clone(),
                right: right.clone(),
                comma: false,
            };
            let (condition, using, after) = self.join_specification(kind, after_right)?;
            self.place(kind, sides, condition, using)?;
            item = item.start..right.end;
            next = after;
        }
        Ok((item, next))
    }

    /// The `primary` at token `index`: a relation, or a parenthesized `from_item` without an
    /// alias (SQJ-2.11). Returns the positions of its relations and the index after it.
    fn primary(&mut self, index: usize, depth: usize) -> Result<(Range<usize>, usize), Failure> {
        if self.is_word(index, "LATERAL") {
            return Err(self.outside(index, "LATERAL"));
        }
        if !self.is_symbol(index, '(') {
            let (position, next) = self.relation(index)?;
            return Ok((position..position + 1, next));
        }
        if depth >= MAXIMUM_DEPTH {
            return Err(unparsable(
                self.sql,
                self.offset(index),
                "the parentheses of FROM are nested deeper than the bound of the expression depth",
            ));
        }
        self.parenthesis.get_or_insert(self.offset(index));
        let (item, close) = self.item(index + 1, depth + 1)?;
        if !self.is_symbol(close, ')') {
            return Err(unparsable(self.sql, self.offset(close), "expected `)`"));
        }
        let after = close + 1;
        let alias = self.is_word(after, "AS")
            || self.token(after).is_some_and(|token| {
                identifier(self.sql, token).is_some() && !is_relation_end(self.sql, token)
            });
        if alias {
            return Err(self.outside(after, "an alias after a parenthesized join"));
        }
        Ok((item, after))
    }

    /// The relation at token `index`, checked against the exposed names before it, and the
    /// index after it.
    fn relation(&mut self, index: usize) -> Result<(usize, usize), Failure> {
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
        let position = self.relations.len();
        self.relations.push(written.relation);
        self.joins.push(None);
        Ok((position, index + written.length))
    }

    /// The `ON` condition or `USING` list of a join of `kind` that starts at token `index`, and
    /// the index after it; neither for `CROSS JOIN`.
    fn join_specification(
        &self,
        kind: RelationJoinKind,
        index: usize,
    ) -> Result<(Option<SqlExpression>, Option<QueryUsing>, usize), Failure> {
        if kind == RelationJoinKind::Cross {
            if self.is_word(index, "ON") {
                return Err(self.outside(index, "CROSS JOIN with ON"));
            }
            return Ok((None, None, index));
        }
        if self.is_word(index, "USING") {
            let (using, after) = using_list(self.sql, self.tokens, index, self.stop, self.after)?;
            return Ok((None, Some(using), after));
        }
        if !self.is_word(index, "ON") {
            return Err(self.outside(index, "a JOIN without ON"));
        }
        let condition_start = index + 1;
        let condition_end = self.condition_end(condition_start);
        let condition = parse_expression(
            self.sql,
            self.tokens,
            condition_start..condition_end,
            self.end,
        )?;
        Ok((Some(condition), None, condition_end))
    }

    /// `EQRY-05` when a function call, rather than a relation of SQJ-2 or a parenthesized
    /// `from_item`, starts at token `index`.
    fn check_target(&self, index: usize) -> Result<(), Failure> {
        let slice = self.tokens.get(index..self.stop).unwrap_or_default();
        let length = dotted_length(self.sql, slice);
        if length > 0 && slice.get(length).is_some_and(|token| token.is_symbol('(')) {
            return Err(self.outside(index, "a join to something other than a relation"));
        }
        Ok(())
    }
}

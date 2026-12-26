//! The keywords of a join and the end of its `ON` condition (SQJ-2.1, SQJ-2.2).

#![expect(
    clippy::arithmetic_side_effects,
    reason = "token indexes and parenthesis depths count the tokens of one SQL text, a Vec length, \
              so adding a few tokens cannot overflow a usize; each subtraction follows the \
              comparison or length check that keeps it from going below zero"
)]

use menura_representations::query_tree::RelationJoinKind;

use super::super::position::{Failure, unparsable};
use super::{FromReader, OTHER_JOINS};

impl FromReader<'_> {
    /// The kind of the join whose keywords start at token `index`, and the index after them.
    pub(super) fn join_kind(&self, index: usize) -> Result<(RelationJoinKind, usize), Failure> {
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

    /// The index where the `ON` condition that starts at `start` ends: the next join, comma,
    /// construct of SQJ-2.2 or closing parenthesis at parenthesis depth 0, or the end of the
    /// clause.
    pub(super) fn condition_end(&self, start: usize) -> usize {
        let mut depth = 0_usize;
        let mut index = start;
        while let Some(token) = self.token(index) {
            if token.is_symbol('(') {
                depth += 1;
            } else if token.is_symbol(')') {
                if depth == 0 {
                    return index;
                }
                depth -= 1;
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

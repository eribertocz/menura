//! The window clause of a window function, inside the parentheses of `OVER`: its
//! `PARTITION BY`, its `ORDER BY` and its frame (SQN-6.3, SQN-6.4).

#![expect(
    clippy::arithmetic_side_effects,
    reason = "token indexes and parenthesis depths count the tokens of one SQL text, a Vec length, \
              so adding a few tokens cannot overflow a usize; each subtraction follows the \
              comparison or length check that keeps it from going below zero"
)]

use std::ops::Range;

use menura_contracts::types::query::{Direction, NullsOrder};
use menura_representations::logical_plan::WindowFrame;

use super::Reader;
use crate::sql::expression::SqlExpression;
use crate::sql::position::{Failure, outside_subset, unparsable};

/// The partition, order and frame of a window clause.
type Clause = (
    Vec<SqlExpression>,
    Vec<(SqlExpression, Direction, NullsOrder)>,
    Option<WindowFrame>,
);

impl Reader<'_> {
    /// The window clause made of the tokens `range`, inside the parentheses of `OVER`.
    pub(super) fn over(&self, range: Range<usize>) -> Result<Clause, Failure> {
        let order_at = self.top_level(range.clone(), |index| {
            self.is_word(index, "ORDER") && self.is_word(index + 1, "BY")
        });
        let frame_at = self.top_level(range.clone(), |index| {
            self.is_word(index, "ROWS") || self.is_word(index, "RANGE")
        });
        let partition_end = order_at.or(frame_at).unwrap_or(range.end);
        let mut partition = Vec::new();
        if self.is_word(range.start, "PARTITION") && self.is_word(range.start + 1, "BY") {
            for part in self.split(range.start + 2..partition_end) {
                partition.push(self.expression(part)?);
            }
        } else if range.start < partition_end {
            return Err(unparsable(
                self.sql,
                self.offset(range.start),
                "expected PARTITION BY, ORDER BY or a frame in OVER (…)",
            ));
        }
        let mut order = Vec::new();
        if let Some(order_at) = order_at {
            for part in self.split(order_at + 2..frame_at.unwrap_or(range.end)) {
                order.push(self.order_item(part)?);
            }
        }
        let frame = frame_at
            .map(|frame_at| self.frame(frame_at..range.end))
            .transpose()?;
        Ok((partition, order, frame))
    }

    /// The first index of `range`, at its depth 0, where `found` holds.
    fn top_level(&self, range: Range<usize>, found: impl Fn(usize) -> bool) -> Option<usize> {
        let mut depth = 0_usize;
        for index in range {
            let token = self.tokens.get(index)?;
            if token.is_symbol('(') {
                depth += 1;
            } else if token.is_symbol(')') {
                depth = depth.saturating_sub(1);
            } else if depth == 0 && found(index) {
                return Some(index);
            }
        }
        None
    }

    /// The `ORDER BY` item of the tokens `range`: `expression [ASC | DESC] [NULLS FIRST |
    /// NULLS LAST]`, NULL sorting as the largest value when the placement is not written
    /// (SQN-6.4).
    fn order_item(
        &self,
        range: Range<usize>,
    ) -> Result<(SqlExpression, Direction, NullsOrder), Failure> {
        let mut stop = range.end;
        let mut nulls = None;
        if stop >= range.start + 2 && self.is_word(stop - 2, "NULLS") {
            nulls = if self.is_word(stop - 1, "FIRST") {
                Some(NullsOrder::First)
            } else if self.is_word(stop - 1, "LAST") {
                Some(NullsOrder::Last)
            } else {
                None
            };
            stop -= 2;
        }
        let mut direction = Direction::Asc;
        if stop > range.start && self.is_word(stop - 1, "DESC") {
            direction = Direction::Desc;
            stop -= 1;
        } else if stop > range.start && self.is_word(stop - 1, "ASC") {
            stop -= 1;
        }
        let nulls = nulls.unwrap_or(match direction {
            Direction::Asc => NullsOrder::Last,
            Direction::Desc => NullsOrder::First,
        });
        Ok((self.expression(range.start..stop)?, direction, nulls))
    }

    /// The frame of the tokens `range` (SQN-6.3).
    fn frame(&self, range: Range<usize>) -> Result<WindowFrame, Failure> {
        let words: Vec<String> = range
            .clone()
            .filter_map(|index| self.tokens.get(index))
            .map(|token| token.text(self.sql).to_ascii_uppercase())
            .collect();
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        let count = |position: usize| {
            self.count(
                &(range.start + position..range.start + position + 1),
                "a frame",
            )
        };
        let frame = match words.as_slice() {
            [
                "ROWS",
                "BETWEEN",
                "UNBOUNDED",
                "PRECEDING",
                "AND",
                "CURRENT",
                "ROW",
            ] => Some(WindowFrame::RowsToCurrent),
            [
                "RANGE",
                "BETWEEN",
                "UNBOUNDED",
                "PRECEDING",
                "AND",
                "CURRENT",
                "ROW",
            ] => Some(WindowFrame::RangeToCurrent),
            ["ROWS", "BETWEEN", _, "PRECEDING", "AND", "CURRENT", "ROW"] => {
                Some(WindowFrame::RowsPrecedingToCurrent(count(2)?))
            }
            ["ROWS", "BETWEEN", _, "PRECEDING", "AND", _, "FOLLOWING"] => {
                Some(WindowFrame::RowsPrecedingToFollowing(count(2)?, count(5)?))
            }
            _ => None,
        };
        frame.ok_or_else(|| {
            outside_subset(
                self.sql,
                self.offset(range.start),
                "a window frame SQN-6.3 does not list",
            )
        })
    }
}

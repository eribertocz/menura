//! The window functions of a query (SQN-6.1): each call with `OVER (…)` in a `SELECT` item,
//! found from the tokens alone. The block parser reads each through a placeholder reference,
//! and the reader of windows reads the call itself.

#![expect(
    clippy::arithmetic_side_effects,
    reason = "token indexes and parenthesis depths count the tokens of one SQL text, a Vec length, \
              so adding a few tokens cannot overflow a usize; each subtraction follows the \
              comparison or length check that keeps it from going below zero"
)]

use super::words::AGGREGATES;
use super::{Clause, NestedText, StructureReader};
use crate::sql::position::outside_subset;

/// A window function of a `SELECT` item: where its tokens are.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::sql::nesting) struct WindowText {
    /// The index of its function name.
    pub(in crate::sql::nesting) name: usize,
    /// The index of the `(` of its arguments.
    pub(in crate::sql::nesting) open: usize,
    /// The index of the `)` of its arguments.
    pub(in crate::sql::nesting) close: usize,
    /// The index of the `)` that ends its `OVER (…)`.
    pub(in crate::sql::nesting) end: usize,
}

/// A parenthesis pair the structure reader has closed: the indices of `(` and `)`.
pub(super) type Closed = (usize, usize);

impl StructureReader<'_> {
    /// The window function whose `OVER` is the token `over`, after the parentheses `closed`,
    /// in `clause`, inside the parentheses opened after the words `enclosing`, pushed to
    /// `windows` when a `SELECT` item holds it; the index of the `)` that ends it. `None` when
    /// `over` starts no window clause.
    ///
    /// A window function elsewhere is left to the expression parser (SQN-6.1). One that holds
    /// a nested query or another window function, or stands inside an aggregate, is recorded
    /// as a failure (SQN-4.1, SQN-6.1).
    pub(super) fn window_at(
        &mut self,
        over: usize,
        closed: Option<Closed>,
        clause: Clause,
        context: (&[Option<usize>], &[NestedText]),
        windows: &mut Vec<WindowText>,
    ) -> Option<usize> {
        let (enclosing, nested) = context;
        let (open, close) = closed.filter(|(_, close)| close + 1 == over)?;
        if !self.is_symbol(over + 1, '(') || open == 0 || clause != Clause::Select {
            return None;
        }
        let end = self.closing(over + 1).ok()?;
        let window = WindowText {
            name: open - 1,
            open,
            close,
            end,
        };
        let inside = |index: usize| window.name < index && index < window.end;
        let construct = if nested.iter().any(|query| inside(query.open)) {
            Some("a subquery in a window function")
        } else if windows.iter().any(|other| inside(other.name)) {
            Some("a window function inside another window function")
        } else if enclosing.iter().any(|word| {
            word.is_some_and(|index| AGGREGATES.iter().any(|name| self.is_word(index, name)))
        }) {
            Some("a window function inside an aggregate")
        } else {
            None
        };
        match construct {
            Some(construct) => {
                let offset = self.offset(window.name);
                self.failures
                    .push(outside_subset(self.sql, offset, construct));
                windows.retain(|other| !inside(other.name));
            }
            None => windows.push(window),
        }
        Some(end)
    }
}

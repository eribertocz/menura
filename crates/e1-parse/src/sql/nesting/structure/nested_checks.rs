//! The checks of each nested query the structure reader finds: where it stands (SQN-1.1,
//! SQN-2.5), whether a derived table has an alias (SQN-2.3) and the shape of a scalar subquery.

#![expect(
    clippy::arithmetic_side_effects,
    reason = "token indexes and parenthesis depths count the tokens of one SQL text, a Vec length, \
              so adding a few tokens cannot overflow a usize; each subtraction follows the \
              comparison or length check that keeps it from going below zero"
)]

use std::ops::Range;

use super::{AGGREGATES, Clause, NestedKind, RELATION_ENDS, StructureReader};
use crate::sql::position::outside_subset;
use crate::sql::relation::identifier;

impl StructureReader<'_> {
    /// What the nested query whose `(` is at `open` is, in `clause`, inside the parentheses
    /// opened after the words `enclosing`; `None`, with its failure recorded, for a nested query
    /// where none can stand (SQN-1.1, SQN-2.5).
    pub(super) fn nested_kind(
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
    pub(super) fn check_nested(&mut self, kind: NestedKind, open: usize, close: usize) {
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
            } else if ["UNION", "INTERSECT", "EXCEPT"]
                .iter()
                .any(|word| self.is_word(index, word))
            {
                Some("a scalar subquery with a set operator")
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

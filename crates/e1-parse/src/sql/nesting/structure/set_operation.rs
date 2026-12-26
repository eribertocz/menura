//! The set operations of a query (SQN-2 grammar, SQN-5.1): its operands, split at the set
//! operators written at depth 0, grouped with `INTERSECT` tighter than `UNION` and `EXCEPT`,
//! which group left to right, and the `ORDER BY` and `LIMIT` after the last operand, which
//! apply to the whole result.

#![expect(
    clippy::arithmetic_side_effects,
    reason = "token indexes and parenthesis depths count the tokens of one SQL text, a Vec length, \
              so adding a few tokens cannot overflow a usize; each subtraction follows the \
              comparison or length check that keeps it from going below zero"
)]

use std::ops::Range;

use menura_representations::logical_plan::SetOperator;

use super::{QueryText, StructureReader};
use crate::sql::position::unparsable;

/// A set operation over two queries.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::sql::nesting) struct SetOperationText {
    /// Its operator.
    pub(in crate::sql::nesting) operator: SetOperator,
    /// Whether it is the `ALL` form.
    pub(in crate::sql::nesting) all: bool,
    /// The index of its operator token.
    pub(in crate::sql::nesting) operator_token: usize,
    /// Its left operand.
    pub(in crate::sql::nesting) left: QueryText,
    /// Its right operand.
    pub(in crate::sql::nesting) right: QueryText,
    /// The tokens of the `ORDER BY` and `LIMIT` that apply to its result: empty for an
    /// operation grouped inside another.
    pub(in crate::sql::nesting) tail: Range<usize>,
}

/// A set operator as written: its token, its operator and form, and the token after it.
struct WrittenOperator {
    token: usize,
    operator: SetOperator,
    all: bool,
    next: usize,
}

/// An operand, or an operation grouped so far, with the tokens it spans.
struct Term {
    text: QueryText,
    span: Range<usize>,
}

impl StructureReader<'_> {
    /// The query made of the tokens `range` when it is a set operation: its operands read as
    /// queries, grouped as SQN-5.1 states. `None` when no set operator stands at depth 0.
    pub(super) fn set_operation(&mut self, range: Range<usize>) -> Option<QueryText> {
        let operators = self.operators(range.clone());
        let last = operators.last()?;
        let tail_start = self.tail_start(last.next..range.end);
        let mut starts = vec![range.start];
        starts.extend(operators.iter().map(|operator| operator.next));
        let mut ends: Vec<usize> = operators.iter().map(|operator| operator.token).collect();
        ends.push(tail_start);
        let mut terms: Vec<Term> = Vec::with_capacity(starts.len());
        for (index, (&start, &end)) in starts.iter().zip(&ends).enumerate() {
            if index + 1 < starts.len() {
                self.check_operand_end(start..end);
            }
            terms.push(self.operand(start..end));
        }
        let text = grouped(terms, &operators)?;
        let operation = text.operation.map(|mut operation| {
            operation.tail = tail_start..range.end;
            operation
        });
        Some(QueryText {
            tokens: range,
            nested: Vec::new(),
            operation,
            windows: Vec::new(),
        })
    }

    /// The set operators written at depth 0 of the tokens `range`, in text order.
    fn operators(&self, range: Range<usize>) -> Vec<WrittenOperator> {
        let mut operators = Vec::new();
        let mut depth = 0_usize;
        for index in range {
            if self.is_symbol(index, '(') {
                depth += 1;
            } else if self.is_symbol(index, ')') {
                depth = depth.saturating_sub(1);
            } else if depth == 0 {
                operators.extend(self.operator_at(index));
            }
        }
        operators
    }

    /// The set operator written at token `index`, with its `ALL` or `DISTINCT`.
    fn operator_at(&self, index: usize) -> Option<WrittenOperator> {
        let operator = [
            ("UNION", SetOperator::Union),
            ("INTERSECT", SetOperator::Intersect),
            ("EXCEPT", SetOperator::Except),
        ]
        .into_iter()
        .find(|(word, _)| self.is_word(index, word))
        .map(|(_, operator)| operator)?;
        let all = self.is_word(index + 1, "ALL");
        let quantified = all || self.is_word(index + 1, "DISTINCT");
        Some(WrittenOperator {
            token: index,
            operator,
            all,
            next: if quantified { index + 2 } else { index + 1 },
        })
    }

    /// The first token of the `ORDER BY` or `LIMIT` at depth 0 of the tokens `range`, the last
    /// operand of a set operation and what follows it; the end of `range` when it has neither.
    fn tail_start(&self, range: Range<usize>) -> usize {
        self.first_order_or_limit(range.clone())
            .unwrap_or(range.end)
    }

    /// The first token of an `ORDER BY` or `LIMIT` at depth 0 of the tokens `range`.
    fn first_order_or_limit(&self, range: Range<usize>) -> Option<usize> {
        let mut depth = 0_usize;
        for index in range {
            if self.is_symbol(index, '(') {
                depth += 1;
            } else if self.is_symbol(index, ')') {
                depth = depth.saturating_sub(1);
            } else if depth == 0
                && (self.is_word(index, "LIMIT")
                    || (self.is_word(index, "ORDER") && self.is_word(index + 1, "BY")))
            {
                return Some(index);
            }
        }
        None
    }

    /// Records a failure for an `ORDER BY` or `LIMIT` that ends an operand before a set
    /// operator outside parentheses, which the grammar of SQN-2 does not have.
    fn check_operand_end(&mut self, range: Range<usize>) {
        if let Some(index) = self.first_order_or_limit(range) {
            self.failures.push(unparsable(
                self.sql,
                self.offset(index),
                "expected a set operator: the operand of a set operator with ORDER BY or LIMIT \
                 is written in parentheses",
            ));
        }
    }

    /// The operand made of the tokens `range`: a query in parentheses, or a block.
    fn operand(&mut self, range: Range<usize>) -> Term {
        if range.is_empty() {
            self.failures.push(unparsable(
                self.sql,
                self.offset(range.start),
                "expected a query",
            ));
        }
        let last = range.end.saturating_sub(1);
        let parenthesized = self.is_symbol(range.start, '(')
            && self
                .closing(range.start)
                .is_ok_and(|close| close == last && last > range.start);
        let text = if parenthesized {
            self.query(range.start + 1..last)
        } else {
            self.query(range.clone())
        };
        Term { text, span: range }
    }
}

/// The operation of `terms` joined by `operators`: each run of `INTERSECT` first, then the
/// others from left to right (SQN-5.1). `None` when there is no operator.
fn grouped(terms: Vec<Term>, operators: &[WrittenOperator]) -> Option<QueryText> {
    let mut terms = terms.into_iter();
    let mut groups: Vec<(Option<&WrittenOperator>, Term)> = vec![(None, terms.next()?)];
    for (operator, term) in operators.iter().zip(terms) {
        if operator.operator == SetOperator::Intersect
            && let Some((before, left)) = groups.pop()
        {
            groups.push((before, combined(left, operator, term)));
        } else {
            groups.push((Some(operator), term));
        }
    }
    let mut groups = groups.into_iter();
    let (_, mut result) = groups.next()?;
    for (operator, term) in groups {
        if let Some(operator) = operator {
            result = combined(result, operator, term);
        }
    }
    result.text.operation.is_some().then_some(result.text)
}

/// The operation `left operator right`.
fn combined(left: Term, operator: &WrittenOperator, right: Term) -> Term {
    let span = left.span.start..right.span.end;
    Term {
        text: QueryText {
            tokens: span.clone(),
            nested: Vec::new(),
            windows: Vec::new(),
            operation: Some(Box::new(SetOperationText {
                operator: operator.operator,
                all: operator.all,
                operator_token: operator.token,
                left: left.text,
                right: right.text,
                tail: span.end..span.end,
            })),
        },
        span,
    }
}

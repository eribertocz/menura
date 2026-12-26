//! `GROUPING (…)` calls in the text of an expression (SQG-3.1): found by their tokens, since
//! the E0F-9 parser does not know them, and each read by that parser as a placeholder reference
//! of the same length, so that every offset of the rest of the text stays where it is written.

#![expect(
    clippy::arithmetic_side_effects,
    reason = "token indexes and parenthesis depths count the tokens of one SQL text, a Vec length, \
              so adding a few tokens cannot overflow a usize; each subtraction follows the \
              comparison or length check that keeps it from going below zero"
)]

use std::ops::Range;

use menura_representations::grouping::GroupingItem;

use super::expression::SqlExpression;
use super::lexer::Token;

/// One `GROUPING (…)` call of an expression, by token index in the whole statement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct GroupingCall {
    /// The index of the token `GROUPING`.
    pub(super) name: usize,
    /// The index of its closing `)`.
    pub(super) close: usize,
    /// The tokens of each argument, in order; empty for a call with no argument.
    pub(super) arguments: Vec<Range<usize>>,
    /// Each argument as read, in order, once the expression is parsed.
    pub(super) parsed: Vec<GroupingArgument>,
}

/// The `GROUPING (…)` calls of an expression, in text order. They are held behind a pointer,
/// and only when there is one, so that an expression, which rarely has any, stays as small as
/// an expression without them.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct GroupingCalls(Option<Box<CallList>>);

/// A non-empty list of calls.
#[derive(Debug, Clone, PartialEq, Eq)]
struct CallList(Vec<GroupingCall>);

impl GroupingCalls {
    /// The calls `calls`, in text order.
    pub(super) fn new(calls: Vec<GroupingCall>) -> Self {
        if calls.is_empty() {
            Self(None)
        } else {
            Self(Some(Box::new(CallList(calls))))
        }
    }

    /// The calls, in text order.
    pub(super) fn as_slice(&self) -> &[GroupingCall] {
        self.0.as_deref().map_or(&[], |list| list.0.as_slice())
    }

    /// Whether there is no call.
    pub(super) fn is_empty(&self) -> bool {
        self.0.is_none()
    }
}

/// An argument of a `GROUPING (…)` call, as read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum GroupingArgument {
    /// A position, written at byte `offset`: never a key of a call (SQG-3.4).
    Position {
        /// The offset of its first byte.
        offset: usize,
    },
    /// An expression, which names a key by expression (SQG-3.1).
    Expression(SqlExpression),
}

/// The `GROUPING (…)` calls of the tokens `range`, in text order: each word `GROUPING`, not
/// after `.`, followed by `(` whose `)` closes within `range`. A call inside the arguments of
/// another is part of that call.
pub(super) fn grouping_calls(
    sql: &str,
    tokens: &[Token],
    range: Range<usize>,
) -> Vec<GroupingCall> {
    let mut calls = Vec::new();
    let mut index = range.start;
    while index < range.end {
        let call = tokens
            .get(index)
            .filter(|token| token.is_keyword(sql, "GROUPING"))
            .filter(|_| !after_dot(tokens, index, range.start))
            .and_then(|_| call_at(tokens, index, range.end));
        match call {
            Some(call) => {
                index = call.close + 1;
                calls.push(call);
            }
            None => index += 1,
        }
    }
    calls
}

/// The call whose name is the token at `name`, when `(` follows it and its `)` comes before
/// token `end`.
fn call_at(tokens: &[Token], name: usize, end: usize) -> Option<GroupingCall> {
    let open = name + 1;
    if !tokens.get(open)?.is_symbol('(') {
        return None;
    }
    let close = matching_close(tokens, open, end)?;
    Some(GroupingCall {
        name,
        close,
        arguments: split_list(tokens, open + 1..close),
        parsed: Vec::new(),
    })
}

/// Whether the token at `index` follows a `.` at or after `start`.
fn after_dot(tokens: &[Token], index: usize, start: usize) -> bool {
    index > start
        && index
            .checked_sub(1)
            .and_then(|before| tokens.get(before))
            .is_some_and(|before| before.is_symbol('.'))
}

/// The index of the `)` that closes the `(` at `open`, before token `end`.
pub(super) fn matching_close(tokens: &[Token], open: usize, end: usize) -> Option<usize> {
    let mut depth = 0_usize;
    for index in open..end {
        let token = tokens.get(index)?;
        if token.is_symbol('(') {
            depth += 1;
        } else if token.is_symbol(')') {
            depth = depth.checked_sub(1)?;
            if depth == 0 {
                return Some(index);
            }
        }
    }
    None
}

/// The tokens `range` split at each `,` outside parentheses; empty for an empty range. An
/// empty part is kept, so that the caller reports it.
pub(super) fn split_list(tokens: &[Token], range: Range<usize>) -> Vec<Range<usize>> {
    if range.is_empty() {
        return Vec::new();
    }
    let mut parts = Vec::new();
    let mut depth = 0_usize;
    let mut start = range.start;
    for index in range.clone() {
        let Some(token) = tokens.get(index) else {
            break;
        };
        if token.is_symbol('(') {
            depth += 1;
        } else if token.is_symbol(')') {
            depth = depth.saturating_sub(1);
        } else if token.is_symbol(',') && depth == 0 {
            parts.push(start..index);
            start = index + 1;
        }
    }
    parts.push(start..range.end);
    parts
}

/// The text that stands for the call at position `index` of an expression, `length` bytes
/// long: its placeholder reference (`GroupingItem::placeholder`), padded with spaces. A call
/// is at least `GROUPING()`, ten bytes, longer than any placeholder of fewer than seven digits.
pub(super) fn placeholder_text(index: usize, length: usize) -> String {
    let text = format!("\"{}\"", GroupingItem::placeholder_name(index));
    format!("{text:<length$}")
}

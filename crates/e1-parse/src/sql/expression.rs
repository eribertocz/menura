//! The expressions of a SQL statement, each read from its own slice of the text by the E0F-9
//! parser (E1-4 "SELECT items", "WHERE").

#![expect(
    clippy::arithmetic_side_effects,
    reason = "token indexes and parenthesis depths count the tokens of one SQL text, a Vec length, \
              so adding a few tokens cannot overflow a usize; each subtraction follows the \
              comparison or length check that keeps it from going below zero"
)]

use std::ops::Range;

use menura_contracts::normalize_unquoted_identifier;
use menura_expressions::{
    ExpressionCode, ExpressionError, ExpressionErrorKind, check_grammar, located_literals, parse,
    parse_with_literal_spans,
};
use menura_model::expression::Expression;

use super::clauses::next_offset;
use super::grouping_calls::{
    GroupingArgument, GroupingCall, GroupingCalls, grouping_calls, placeholder_text,
};
use super::lexer::{Token, TokenKind};
use super::numbers::integer_literal;
use super::position::{Failure, invalid_expression, outside_subset, unparsable};
use crate::error::ParseErrorCode;

/// `AGG`, which `MEASURE` is written as before the E0F-9 parser reads it, padded to the length
/// of `MEASURE` so that offsets in the text do not move.
const MEASURE_AS_AGG: &str = "AGG    ";

/// An expression of the statement.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct SqlExpression {
    /// The parsed tree, or the E1-4.12 failure of a text that parses but is invalid, which is
    /// reported at the step of its clause (E1-4.11).
    pub(super) parsed: Result<Expression, Failure>,
    /// Its tokens.
    pub(super) tokens: Range<usize>,
    /// The offset of its first byte in the SQL text.
    pub(super) start: usize,
    /// The text as written.
    pub(super) text: String,
    /// The offset in the SQL text of each located literal of the tree (E0F-3.1, E0F-12.4), in written order; empty
    /// when the tree has none or does not parse.
    pub(super) literal_offsets: Vec<usize>,
    /// The offset of the first reference of more than two parts, whose `E0F-02` is `EQRY-05`
    /// in a query with a join (SQJ-2.4); `None` when it has none.
    pub(super) long_reference: Option<usize>,
    /// Its `GROUPING (…)` calls, in text order, each read as the placeholder of its position
    /// (SQG-3.1).
    pub(super) grouping_calls: GroupingCalls,
}

impl SqlExpression {
    /// The parsed tree.
    ///
    /// # Errors
    ///
    /// The E1-4.12 failure of an expression that parses but is invalid.
    pub(super) fn tree(&self) -> Result<&Expression, Failure> {
        self.parsed.as_ref().map_err(Clone::clone)
    }

    /// Makes this an expression of a query with a join: a reference of more than two parts is
    /// then `EQRY-05` instead of `E0F-02` (SQJ-2.4), reported at the step of its clause.
    pub(super) fn join_query(&mut self, sql: &str) {
        if let Some(offset) = self.long_reference {
            self.parsed = Err(outside_subset(
                sql,
                offset,
                "a reference of more than two parts in a query with a join",
            ));
        }
    }
}

/// The text of the expression error of a reference of more than two parts.
const LONG_REFERENCE: &str = "a reference with more than two parts";

/// Parses the tokens `range` of `tokens` as one expression of the E0F-2 language, with
/// `MEASURE(metric)` read as `AGG(metric)` (E1-4 "SELECT items"). The text is read up to byte
/// `end`.
///
/// # Errors
///
/// `EQRY-05` when the text does not parse or is deeper than the bound of E0F-2.2 (E1-4.5),
/// detected where a reader of the whole text would detect it, or has a window function (E1-4
/// "Statement"). A text that parses with a
/// construct outside the E0F-2 subset is not an error here: its `E0F-02` (E1-4.12) is kept in
/// [`SqlExpression::parsed`], once the rest of the text is read with the grammar alone, so that
/// a later syntax error or over-deep part is still `EQRY-05` (E1-4.11 step 1).
pub(super) fn parse_expression(
    sql: &str,
    tokens: &[Token],
    range: Range<usize>,
    end: usize,
) -> Result<SqlExpression, Failure> {
    let slice = tokens.get(range.clone()).unwrap_or_default();
    let (Some(first), Some(last)) = (slice.first(), slice.last()) else {
        let offset = next_offset(tokens, range.start, end);
        return Err(unparsable(sql, offset, "expected an expression"));
    };
    let (start, stop) = (first.start, last.end);
    let (text, calls) = parsed_text(sql, tokens, range.clone(), end)?;
    let failure = |error: ExpressionError| {
        let offset = start + error.span().start;
        match (error.code(), error.kind()) {
            (ExpressionCode::Unparsable, ExpressionErrorKind::UnexpectedEnd { .. }) => unparsable(
                sql,
                next_offset(tokens, range.end, end),
                &error.kind().to_string(),
            ),
            (ExpressionCode::Unparsable, kind)
            | (ExpressionCode::OutsideSubset, kind @ ExpressionErrorKind::TooDeep { .. }) => {
                unparsable(sql, offset, &kind.to_string())
            }
            (ExpressionCode::OutsideSubset, ExpressionErrorKind::WindowFunction) => {
                outside_subset(sql, offset, "a window function")
            }
            (ExpressionCode::OutsideSubset, kind) => {
                invalid_expression(sql, offset, &kind.to_string())
            }
        }
    };
    let parsed = parse_with_literal_spans(&text);
    let long_reference = parsed
        .as_ref()
        .err()
        .and_then(long_reference)
        .map(|offset| start + offset);
    let literal_offsets = literal_offsets(parsed.as_ref().ok(), start);
    let parsed = parsed.map(|(tree, _)| tree).map_err(failure);
    if let Err(invalid) = &parsed {
        if invalid.error.code != ParseErrorCode::E0f02 {
            return Err(invalid.clone());
        }
        check_grammar(&text).map_err(failure)?;
    }
    Ok(SqlExpression {
        parsed,
        tokens: range,
        start,
        text: sql.get(start..stop).unwrap_or_default().to_owned(),
        literal_offsets,
        long_reference,
        grouping_calls: GroupingCalls::new(calls),
    })
}

/// The text of the non-empty tokens `range` as the E0F-9 parser reads it (see [`rewritten`]),
/// and its `GROUPING (…)` calls, in text order, with their arguments read.
///
/// # Errors
///
/// `EQRY-05` when an argument of a call does not parse (E1-4.5).
fn parsed_text(
    sql: &str,
    tokens: &[Token],
    range: Range<usize>,
    end: usize,
) -> Result<(String, Vec<GroupingCall>), Failure> {
    let slice = tokens.get(range.clone()).unwrap_or_default();
    let start = slice.first().map_or(0, |token| token.start);
    let stop = slice.last().map_or(start, |token| token.end);
    let calls = parsed_grouping_calls(sql, tokens, range.clone(), end)?;
    let written = Written {
        slice,
        first: range.start,
        calls: &calls,
    };
    let text = rewritten(sql, &written, start, stop, None);
    Ok((text, calls))
}

/// The `GROUPING (…)` calls of the tokens `range`, in text order, with their arguments read.
///
/// # Errors
///
/// `EQRY-05` when an argument does not parse (E1-4.5).
fn parsed_grouping_calls(
    sql: &str,
    tokens: &[Token],
    range: Range<usize>,
    end: usize,
) -> Result<Vec<GroupingCall>, Failure> {
    let mut calls = grouping_calls(sql, tokens, range);
    for call in &mut calls {
        call.parsed = call
            .arguments
            .iter()
            .map(|argument| grouping_argument(sql, tokens, argument.clone(), end))
            .collect::<Result<_, _>>()?;
    }
    Ok(calls)
}

/// The argument of a `GROUPING (…)` call made of the tokens `range`: a position or an
/// expression (SQG-3.1).
///
/// # Errors
///
/// `EQRY-05` when it does not parse (E1-4.5).
fn grouping_argument(
    sql: &str,
    tokens: &[Token],
    range: Range<usize>,
    end: usize,
) -> Result<GroupingArgument, Failure> {
    if integer_literal(sql, tokens, range.clone()).is_some() {
        let offset = next_offset(tokens, range.start, end);
        return Ok(GroupingArgument::Position { offset });
    }
    parse_expression(sql, tokens, range, end).map(GroupingArgument::Expression)
}

/// The offset in the SQL text of each located literal of `parsed`, a tree and the spans of its
/// literals within a text that starts at byte `start`; empty when they do not match.
fn literal_offsets(
    parsed: Option<&(Expression, Vec<menura_expressions::Span>)>,
    start: usize,
) -> Vec<usize> {
    match parsed {
        Some((tree, spans)) if located_literals(tree).len() == spans.len() => {
            spans.iter().map(|span| start + span.start).collect()
        }
        _ => Vec::new(),
    }
}

/// The offset within its text of the reference of more than two parts that `error` reports.
fn long_reference(error: &ExpressionError) -> Option<usize> {
    match error.kind() {
        ExpressionErrorKind::UnsupportedConstruct(construct) if *construct == LONG_REFERENCE => {
            Some(error.span().start)
        }
        _ => None,
    }
}

/// The tree that compares `expression` with another: its text with every word in upper case
/// (E0D-1.1 for regular identifiers) and without the qualifiers in `qualifiers`, the `FROM`
/// alias and dataset name as E0D-1.1 compares them (E1-4.11). `None` when it does not parse.
pub(super) fn comparison_key(
    sql: &str,
    tokens: &[Token],
    expression: &SqlExpression,
    qualifiers: &[String],
) -> Option<Expression> {
    let slice = tokens.get(expression.tokens.clone())?;
    let stop = slice.last()?.end;
    let written = Written {
        slice,
        first: expression.tokens.start,
        calls: expression.grouping_calls.as_slice(),
    };
    parse(&rewritten(
        sql,
        &written,
        expression.start,
        stop,
        Some(qualifiers),
    ))
    .ok()
}

/// The tokens of an expression: `slice`, whose first token has index `first` in the
/// statement, and its `GROUPING (…)` calls.
struct Written<'tokens> {
    slice: &'tokens [Token],
    first: usize,
    calls: &'tokens [GroupingCall],
}

/// The text `start..stop` of `sql`, with each `MEASURE` before `(` written as `AGG` and each
/// `GROUPING (…)` call as its placeholder. With `key` qualifiers, the text of a comparison key:
/// every word in upper case, and each qualifier of `qualifiers` removed with its `.`.
fn rewritten(
    sql: &str,
    written: &Written<'_>,
    start: usize,
    stop: usize,
    key: Option<&[String]>,
) -> String {
    let slice = written.slice;
    let mut text = String::with_capacity(stop.saturating_sub(start));
    let mut copied = start;
    let mut index = 0;
    while let Some(token) = slice.get(index) {
        let call = written
            .calls
            .iter()
            .position(|call| call.name == written.first + index);
        if let Some((position, call)) =
            call.and_then(|position| written.calls.get(position).map(|call| (position, call)))
        {
            let close = call.close.saturating_sub(written.first);
            let end = slice.get(close).map_or(token.end, |last| last.end);
            text.push_str(sql.get(copied..token.start).unwrap_or_default());
            text.push_str(&placeholder_text(position, end.saturating_sub(token.start)));
            copied = end;
            index = close + 1;
            continue;
        }
        let removed =
            key.is_some_and(|qualifiers| is_removed_qualifier(sql, slice, index, qualifiers));
        let replacement = if removed {
            index += 1;
            Some(String::new())
        } else if token.kind != TokenKind::Word {
            None
        } else if slice.get(index + 1).is_some_and(|next| next.is_symbol('('))
            && token.is_keyword(sql, "MEASURE")
        {
            Some(MEASURE_AS_AGG.to_owned())
        } else {
            key.map(|_| normalize_unquoted_identifier(token.text(sql)))
        };
        if let Some(replacement) = replacement {
            text.push_str(sql.get(copied..token.start).unwrap_or_default());
            text.push_str(&replacement);
            copied = slice.get(index).map_or(token.end, |last| last.end);
        }
        index += 1;
    }
    text.push_str(sql.get(copied..stop).unwrap_or_default());
    text
}

/// Whether `slice[index]` is a qualifier of `qualifiers` followed by `.` and a name, and not
/// itself after a `.`.
fn is_removed_qualifier(sql: &str, slice: &[Token], index: usize, qualifiers: &[String]) -> bool {
    let (Some(token), Some(dot), Some(name)) =
        (slice.get(index), slice.get(index + 1), slice.get(index + 2))
    else {
        return false;
    };
    let after_dot = index
        .checked_sub(1)
        .and_then(|before| slice.get(before))
        .is_some_and(|before| before.is_symbol('.'));
    let is_name =
        |token: &Token| matches!(token.kind, TokenKind::Word | TokenKind::QuotedIdentifier);
    is_name(token)
        && dot.is_symbol('.')
        && is_name(name)
        && !after_dot
        && qualifiers.contains(&name_key(sql, token))
}

/// The name a word or a delimited identifier writes, as E0D-1.1 compares it.
pub(super) fn name_key(sql: &str, token: &Token) -> String {
    let text = token.text(sql);
    match token.kind {
        TokenKind::QuotedIdentifier => text
            .get(1..text.len().saturating_sub(1))
            .unwrap_or_default()
            .replace("\"\"", "\""),
        _ => normalize_unquoted_identifier(text),
    }
}

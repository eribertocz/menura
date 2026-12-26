//! The text of one query of a statement, as the block parser reads it: every byte outside the
//! query is blank, and each nested query is replaced by a placeholder of at most its own length,
//! so that every offset, line and column of the query is the one of the statement.

#![expect(
    clippy::arithmetic_side_effects,
    reason = "offsets, lengths and counts of one SQL text are bounded by its byte length, a \
              String length, so their sums cannot overflow a usize; each subtraction follows the loop or comparison that \
              keeps it from going below zero"
)]

use crate::sql::lexer::{Token, TokenKind};

use super::structure::{NestedKind, QueryText};

/// A delimited identifier that no token of the statement writes: the qualifier of the
/// references that stand for scalar subqueries, and the name of the relation that stands for a
/// derived table. It is `$`, repeated until no delimited identifier of `tokens` is it.
pub(super) fn placeholder_qualifier(sql: &str, tokens: &[Token]) -> String {
    let mut used: Vec<&str> = tokens
        .iter()
        .filter(|token| token.kind == TokenKind::QuotedIdentifier)
        .filter_map(|token| sql.get(token.start + 1..token.end.saturating_sub(1)))
        .filter(|inner| !inner.is_empty() && inner.bytes().all(|byte| byte == b'$'))
        .collect();
    used.sort_unstable();
    used.dedup();
    "$".repeat(used.iter().map(|inner| inner.len()).max().unwrap_or(0) + 1)
}

/// The text of `query`, whose text ends at byte `end`, with every other character of `sql`
/// blank, each nested query replaced by its placeholder: `"q"` for a derived table, `"q"."n"`
/// for the n-th scalar subquery, from 1; and each window function of a `SELECT` item by
/// `"q"."wn"` for the n-th, from 1 (SQN-6.1). `None` when a placeholder is longer than what it
/// replaces.
pub(super) fn masked(
    sql: &str,
    tokens: &[Token],
    query: &QueryText,
    qualifier: &str,
    end: usize,
) -> Option<String> {
    let first = tokens
        .get(query.tokens.start)
        .map_or(end, |token| token.start)
        .min(end);
    let last = query
        .tokens
        .end
        .checked_sub(1)
        .and_then(|index| tokens.get(index))
        .map_or(first, |token| token.end)
        .clamp(first, end);
    let mut text = blank(sql.get(..first)?);
    let mut copied = first;
    for (start, stop, placeholder) in replacements(tokens, query, qualifier) {
        if start < copied || stop > last {
            continue;
        }
        text.push_str(sql.get(copied..start)?);
        text.push_str(&replaced(sql.get(start..stop)?, &placeholder)?);
        copied = stop;
    }
    text.push_str(sql.get(copied..last)?);
    text.push_str(&blank(sql.get(last..)?));
    Some(text)
}

/// The byte ranges of `query` that placeholders replace, each with its placeholder, in text
/// order: its nested queries and its window functions.
fn replacements(
    tokens: &[Token],
    query: &QueryText,
    qualifier: &str,
) -> Vec<(usize, usize, String)> {
    let mut scalars = 0_usize;
    let mut found: Vec<(usize, usize, String)> = query
        .nested
        .iter()
        .filter_map(|nested| {
            let (open, close) = (tokens.get(nested.open)?, tokens.get(nested.close)?);
            let placeholder = match nested.kind {
                NestedKind::Derived => format!("\"{qualifier}\""),
                NestedKind::Scalar(_) => {
                    scalars += 1;
                    format!("\"{qualifier}\".\"{scalars}\"")
                }
            };
            Some((open.start, close.end, placeholder))
        })
        .collect();
    found.extend(
        query
            .windows
            .iter()
            .enumerate()
            .filter_map(|(index, window)| {
                let (name, end) = (tokens.get(window.name)?, tokens.get(window.end)?);
                let placeholder = format!("\"{qualifier}\".\"w{}\"", index + 1);
                Some((name.start, end.end, placeholder))
            }),
    );
    found.sort_by_key(|(start, _, _)| *start);
    found
}

/// The text of the block that returns the result of `query`, a set operation whose text ends
/// at byte `end`: `SELECT * FROM "q"`, written in place of its operands, then its `ORDER BY`
/// and `LIMIT` where they stand (SQN-5). `None` when its operands are too short to hold it.
pub(super) fn set_operation_shell(
    sql: &str,
    tokens: &[Token],
    query: &QueryText,
    tail: std::ops::Range<usize>,
    qualifier: &str,
    end: usize,
) -> Option<String> {
    let start = |index: usize| tokens.get(index).map_or(end, |token| token.start).min(end);
    let first = start(query.tokens.start);
    let tail_start = start(tail.start);
    let last = tail
        .end
        .checked_sub(1)
        .filter(|&index| index >= tail.start)
        .and_then(|index| tokens.get(index))
        .map_or(tail_start, |token| token.end)
        .clamp(tail_start, end);
    let body = sql.get(first..tail_start)?.trim_end();
    let quoted = format!("\"{qualifier}\"");
    let mut text = blank(sql.get(..first)?);
    text.push_str(&placed(body, &["SELECT", "*", "FROM", &quoted])?);
    text.push_str(&blank(sql.get(first + body.len()..tail_start)?));
    text.push_str(sql.get(tail_start..last)?);
    text.push_str(&blank(sql.get(last..)?));
    Some(text)
}

/// `text` replaced by blanks and the words `words`, in order, each separated from the one
/// before by at least one blank, each on the first line of `text` where it fits after the
/// one before. `None` when they do not fit.
fn placed(text: &str, words: &[&str]) -> Option<String> {
    let mut result = String::with_capacity(text.len());
    let mut words = words.iter().peekable();
    for (index, line) in text.split('\n').enumerate() {
        if index > 0 {
            result.push('\n');
        }
        let mut written = String::new();
        let mut used = 0_usize;
        while let Some(word) = words.peek() {
            let gap = usize::from(used > 0);
            if used + gap + word.len() > line.len() {
                break;
            }
            written.push_str(&" ".repeat(gap));
            written.push_str(word);
            used += gap + word.len();
            words.next();
        }
        let mut consumed = 0;
        let mut characters = line.chars();
        while consumed < used {
            consumed += characters.next()?.len_utf8();
        }
        result.push_str(&written);
        result.push_str(&" ".repeat(consumed - used));
        result.push_str(&blank(line.get(consumed..)?));
    }
    words.peek().is_none().then_some(result)
}

/// `text` with every character replaced by whitespace of the same length in bytes, a line break
/// kept, so that offsets and lines do not move, nor columns for characters of up to three bytes.
fn blank(text: &str) -> String {
    text.chars()
        .map(|character| match character.len_utf8() {
            _ if character == '\n' => "\n",
            1 => " ",
            2 => "\u{85}",
            3 => "\u{2000}",
            _ => "\u{85}\u{85}",
        })
        .collect()
}

/// `text`, a nested query, replaced by blanks and `placeholder`, which takes the place of the
/// first characters of the first line of `text` whose bytes it at most fills. `None` when no line
/// of `text` is long enough.
fn replaced(text: &str, placeholder: &str) -> Option<String> {
    let mut result = String::with_capacity(text.len());
    let mut placed = false;
    for (index, line) in text.split('\n').enumerate() {
        if index > 0 {
            result.push('\n');
        }
        if placed || line.len() < placeholder.len() {
            result.push_str(&blank(line));
            continue;
        }
        let mut consumed = 0;
        let mut characters = line.chars();
        while consumed < placeholder.len() {
            consumed += characters.next()?.len_utf8();
        }
        result.push_str(placeholder);
        result.push_str(&" ".repeat(consumed - placeholder.len()));
        result.push_str(&blank(line.get(consumed..)?));
        placed = true;
    }
    placed.then_some(result)
}

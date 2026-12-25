//! The text of one query of a statement, as the block parser reads it: every byte outside the
//! query is blank, and each nested query is replaced by a placeholder of at most its own length,
//! so that every offset, line and column of the query is the one of the statement.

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
/// blank and each nested query replaced by its placeholder: `"q"` for a derived table, `"q"."n"`
/// for the n-th scalar subquery, from 1. `None` when a placeholder is longer than its nested
/// query.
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
    let mut scalars = 0_usize;
    for nested in &query.nested {
        let (Some(open), Some(close)) = (tokens.get(nested.open), tokens.get(nested.close)) else {
            continue;
        };
        if open.start < copied || close.end > last {
            continue;
        }
        text.push_str(sql.get(copied..open.start)?);
        let placeholder = match nested.kind {
            NestedKind::Derived => format!("\"{qualifier}\""),
            NestedKind::Scalar(_) => {
                scalars += 1;
                format!("\"{qualifier}\".\"{scalars}\"")
            }
        };
        text.push_str(&replaced(sql.get(open.start..close.end)?, &placeholder)?);
        copied = close.end;
    }
    text.push_str(sql.get(copied..last)?);
    text.push_str(&blank(sql.get(last..)?));
    Some(text)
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

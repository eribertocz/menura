//! The first pass over `GROUP BY`: each element as written (SQG-2), its keys parsed. A construct
//! outside the subset (SQG-2.5) is kept in its element and reported at step 5 of E1-4.11
//! (SQG-4.1); a text that does not parse is reported at once, at step 1.

#![expect(
    clippy::arithmetic_side_effects,
    reason = "token indexes and parenthesis depths count the tokens of one SQL text, a Vec length, \
              so adding a few tokens cannot overflow a usize; each subtraction follows the \
              comparison or length check that keeps it from going below zero"
)]

use std::ops::Range;

use super::expression::{SqlExpression, parse_expression};
use super::grouping_calls::{matching_close, split_list};
use super::lexer::Token;
use super::numbers::integer_literal;
use super::position::{Failure, outside_subset, unparsable};

/// The `GROUP BY` clause as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Grouping {
    /// No `GROUP BY`: the result is one row.
    None,
    /// `GROUP BY ALL`, alone.
    All,
    /// `GROUP BY` elements, in the order written.
    Elements(Vec<GroupElement>),
}

/// One key of an element: a non-aggregated `SELECT` item by expression or position (SQG-2.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum GroupEntry {
    /// A position, from 1, as written at byte `offset`.
    Position {
        /// The position, as written.
        position: u64,
        /// The offset of its first byte.
        offset: usize,
    },
    /// An expression written as a non-aggregated item.
    Expression(SqlExpression),
}

/// One element of `GROUP BY` (SQG-2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum GroupElement {
    /// A key.
    Key(GroupEntry),
    /// `ROLLUP (k1, …, kn)`.
    Rollup(Vec<GroupEntry>),
    /// `CUBE (k1, …, kn)`.
    Cube(Vec<GroupEntry>),
    /// `GROUPING SETS (…)`: the keys of each set, in order.
    Sets(Vec<Vec<GroupEntry>>),
    /// `( )`.
    Empty,
    /// A construct outside the subset (SQG-2.5), reported at step 5.
    Outside(Failure),
}

impl GroupElement {
    /// Every expression key of the element, in text order.
    pub(super) fn expressions_mut(&mut self) -> Vec<&mut SqlExpression> {
        let entries: Vec<&mut GroupEntry> = match self {
            Self::Key(entry) => vec![entry],
            Self::Rollup(entries) | Self::Cube(entries) => entries.iter_mut().collect(),
            Self::Sets(sets) => sets.iter_mut().flatten().collect(),
            Self::Empty | Self::Outside(_) => Vec::new(),
        };
        entries
            .into_iter()
            .filter_map(|entry| match entry {
                GroupEntry::Expression(expression) => Some(expression),
                GroupEntry::Position { .. } => None,
            })
            .collect()
    }
}

/// Reads the `GROUP BY` clause made of the element ranges `entries`, or its absence.
///
/// # Errors
///
/// `EQRY-05` when a key does not parse or an element is malformed (E1-4.5). The text is read
/// up to byte `end`.
pub(super) fn grouping(
    sql: &str,
    tokens: &[Token],
    entries: Option<Vec<Range<usize>>>,
    end: usize,
) -> Result<Grouping, Failure> {
    let Some(entries) = entries else {
        return Ok(Grouping::None);
    };
    let reader = Reader { sql, tokens, end };
    if let [only] = entries.as_slice()
        && reader.is_all(only)
    {
        return Ok(Grouping::All);
    }
    entries
        .into_iter()
        .map(|range| reader.element(range))
        .collect::<Result<_, _>>()
        .map(Grouping::Elements)
}

/// Reads the elements of one statement.
struct Reader<'text> {
    sql: &'text str,
    tokens: &'text [Token],
    end: usize,
}

impl Reader<'_> {
    /// The element of the tokens `range`.
    fn element(&self, range: Range<usize>) -> Result<GroupElement, Failure> {
        let offset = self.offset(range.start);
        if self.is_all(&range) {
            return Ok(GroupElement::Outside(outside_subset(
                self.sql,
                offset,
                "GROUP BY ALL together with another element",
            )));
        }
        if let Some((keyword, inner)) = self.call(&range, &["ROLLUP", "CUBE"]) {
            return self.rollup_or_cube(&keyword, inner, offset);
        }
        if let Some(inner) = self.grouping_sets(&range) {
            return self.sets(inner);
        }
        if let Some(inner) = self.parenthesized(&range) {
            let parts = split_list(self.tokens, inner);
            return match parts.as_slice() {
                [] => Ok(GroupElement::Empty),
                [_] => self.key(range).map(GroupElement::Key),
                _ => Ok(GroupElement::Outside(outside_subset(
                    self.sql,
                    offset,
                    "a parenthesized list of keys outside GROUPING SETS",
                ))),
            };
        }
        self.key(range).map(GroupElement::Key)
    }

    /// `ROLLUP (…)` or `CUBE (…)` whose keys are the tokens `inner`.
    fn rollup_or_cube(
        &self,
        keyword: &str,
        inner: Range<usize>,
        offset: usize,
    ) -> Result<GroupElement, Failure> {
        let parts = split_list(self.tokens, inner);
        if parts.is_empty() {
            let construct = format!("{keyword} with no key");
            return Ok(GroupElement::Outside(outside_subset(
                self.sql, offset, &construct,
            )));
        }
        let mut keys = Vec::new();
        for part in parts {
            match self.inner_key(part, keyword)? {
                Ok(key) => keys.push(key),
                Err(outside) => return Ok(GroupElement::Outside(outside)),
            }
        }
        Ok(match keyword {
            "ROLLUP" => GroupElement::Rollup(keys),
            _ => GroupElement::Cube(keys),
        })
    }

    /// `GROUPING SETS (…)` whose sets are the tokens `inner`.
    fn sets(&self, inner: Range<usize>) -> Result<GroupElement, Failure> {
        let parts = split_list(self.tokens, inner.clone());
        if parts.is_empty() {
            return Err(unparsable(
                self.sql,
                self.offset(inner.end),
                "expected a grouping set",
            ));
        }
        let mut sets = Vec::new();
        for part in parts {
            let set = match self.parenthesized(&part) {
                Some(keys) => split_list(self.tokens, keys)
                    .into_iter()
                    .map(|key| self.inner_key(key, "GROUPING SETS"))
                    .collect::<Result<Result<Vec<_>, _>, _>>()?,
                None => self.inner_key(part, "GROUPING SETS")?.map(|key| vec![key]),
            };
            match set {
                Ok(set) => sets.push(set),
                Err(outside) => return Ok(GroupElement::Outside(outside)),
            }
        }
        Ok(GroupElement::Sets(sets))
    }

    /// A key inside `ROLLUP`, `CUBE` or `GROUPING SETS` (`within`): the key, or the construct
    /// outside the subset it is (SQG-2.5).
    fn inner_key(
        &self,
        range: Range<usize>,
        within: &str,
    ) -> Result<Result<GroupEntry, Failure>, Failure> {
        let offset = self.offset(range.start);
        if range.is_empty() {
            return Err(unparsable(self.sql, offset, "expected a key"));
        }
        let nested = self.call(&range, &["ROLLUP", "CUBE"]).is_some()
            || self.grouping_sets(&range).is_some();
        if nested {
            let construct = format!("ROLLUP, CUBE or GROUPING SETS inside {within}");
            return Ok(Err(outside_subset(self.sql, offset, &construct)));
        }
        if let Some(inner) = self.parenthesized(&range)
            && split_list(self.tokens, inner).len() != 1
        {
            let construct = format!("a parenthesized list of keys inside {within}");
            return Ok(Err(outside_subset(self.sql, offset, &construct)));
        }
        self.key(range).map(Ok)
    }

    /// A key: a position or an expression.
    fn key(&self, range: Range<usize>) -> Result<GroupEntry, Failure> {
        let offset = self.offset(range.start);
        Ok(
            match integer_literal(self.sql, self.tokens, range.clone()) {
                Some(position) => GroupEntry::Position { position, offset },
                None => GroupEntry::Expression(parse_expression(
                    self.sql,
                    self.tokens,
                    range,
                    self.end,
                )?),
            },
        )
    }

    /// The keyword of `keywords` the tokens `range` start with and the tokens between the `(`
    /// that follows it and the `)` that ends `range`.
    fn call(&self, range: &Range<usize>, keywords: &[&str]) -> Option<(String, Range<usize>)> {
        let first = self.tokens.get(range.start)?;
        let keyword = keywords
            .iter()
            .find(|keyword| first.is_keyword(self.sql, keyword))?;
        let inner = self.closed_from(range.start + 1, range)?;
        Some(((*keyword).to_owned(), inner))
    }

    /// The tokens inside `GROUPING SETS (…)`, when the tokens `range` are that.
    fn grouping_sets(&self, range: &Range<usize>) -> Option<Range<usize>> {
        let grouping = self.tokens.get(range.start)?;
        let sets = self.tokens.get(range.start + 1)?;
        if !(grouping.is_keyword(self.sql, "GROUPING") && sets.is_keyword(self.sql, "SETS")) {
            return None;
        }
        self.closed_from(range.start + 2, range)
    }

    /// The tokens inside the parentheses, when the tokens `range` are one parenthesized list.
    fn parenthesized(&self, range: &Range<usize>) -> Option<Range<usize>> {
        self.closed_from(range.start, range)
    }

    /// The tokens between the `(` at `open` and the `)` that closes it, when that `)` is the
    /// last token of `range`.
    fn closed_from(&self, open: usize, range: &Range<usize>) -> Option<Range<usize>> {
        if !self.tokens.get(open)?.is_symbol('(') {
            return None;
        }
        let close = matching_close(self.tokens, open, range.end)?;
        (close + 1 == range.end).then_some(open + 1..close)
    }

    /// Whether the tokens `range` are `ALL` alone.
    fn is_all(&self, range: &Range<usize>) -> bool {
        match self.tokens.get(range.clone()) {
            Some([only]) => only.is_keyword(self.sql, "ALL"),
            _ => false,
        }
    }

    /// The offset of the token at `index`, or the end of the text.
    fn offset(&self, index: usize) -> usize {
        self.tokens
            .get(index)
            .map_or(self.sql.len(), |token| token.start)
    }
}

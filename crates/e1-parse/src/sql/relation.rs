//! One relation of `FROM`: `<model>.<dataset> [[AS] alias]` (E1-4 "FROM", QRY-5.1, SQJ-2).

#![expect(
    clippy::arithmetic_side_effects,
    reason = "token indexes and parenthesis depths count the tokens of one SQL text, a Vec length, \
              so adding a few tokens cannot overflow a usize; each subtraction follows the \
              comparison or length check that keeps it from going below zero"
)]

use menura_contracts::normalize_unquoted_identifier;
use menura_model::expression::Identifier;
use menura_representations::query_tree::QueryRelation;

use super::lexer::{Token, TokenKind};
use super::position::{Failure, location, outside_subset, unparsable};

/// Words that end a relation: they start a join, its condition, or a construct of SQJ-2.2, so
/// they are never read as an alias.
const RELATION_ENDS: [&str; 16] = [
    "JOIN",
    "INNER",
    "LEFT",
    "RIGHT",
    "FULL",
    "CROSS",
    "OUTER",
    "NATURAL",
    "ON",
    "USING",
    "SEMI",
    "ANTI",
    "ASOF",
    "POSITIONAL",
    "LATERAL",
    "WHERE",
];

/// A relation as written, with the offset of its exposed name (SQJ-2.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct WrittenRelation {
    /// The relation.
    pub(super) relation: QueryRelation,
    /// The offset of its exposed name: its alias, or else its dataset part.
    pub(super) name_offset: usize,
    /// The number of tokens it spans.
    pub(super) length: usize,
    /// Whether its name has one part: a common table expression or a derived table, whose
    /// model and dataset parts are both that name (SQN-2.2).
    pub(super) one_part: bool,
}

impl WrittenRelation {
    /// The exposed name after the upper-case mapping of E0D-1.1, delimited or not (SQJ-2.3).
    pub(super) fn exposed_name(&self) -> String {
        let name = self
            .relation
            .alias
            .as_ref()
            .unwrap_or(&self.relation.dataset);
        normalize_unquoted_identifier(name.text())
    }
}

/// Reads the relation at the start of `slice`: a name of one or two parts, then an optional
/// `[AS] alias`. `after` is the offset where the clause ends.
///
/// # Errors
///
/// `EQRY-05` for a name of three or more parts (SQN-2.2), or `AS` without an alias.
pub(super) fn written_relation(
    sql: &str,
    slice: &[Token],
    after: usize,
) -> Result<WrittenRelation, Failure> {
    let (model, dataset, name_length) = relation_name(sql, slice)?;
    let one_part = name_length == 1;
    let dataset_offset = slice
        .get(name_length.saturating_sub(1))
        .map_or(after, |token| token.start);
    let rest = slice.get(name_length..).unwrap_or_default();
    let (alias, alias_length) = relation_alias(sql, rest, after)?;
    let name_offset = match alias_length {
        0 => dataset_offset,
        length => rest
            .get(length - 1)
            .map_or(dataset_offset, |token| token.start),
    };
    Ok(WrittenRelation {
        relation: QueryRelation {
            model,
            dataset,
            alias,
            origin: location(sql, slice.first().map_or(sql.len(), |token| token.start)),
        },
        name_offset,
        length: name_length + alias_length,
        one_part,
    })
}

/// The number of tokens of the dotted name that `slice` starts with, `a.b.c` included.
pub(super) fn dotted_length(sql: &str, slice: &[Token]) -> usize {
    let mut index = 0;
    while slice
        .get(index)
        .and_then(|token| identifier(sql, token))
        .is_some()
    {
        index += 1;
        if !slice.get(index).is_some_and(|token| token.is_symbol('.')) {
            break;
        }
        index += 1;
    }
    index
}

/// The model and dataset names that `slice` starts with, and the number of their tokens; a name
/// of one part is both.
fn relation_name(sql: &str, slice: &[Token]) -> Result<(Identifier, Identifier, usize), Failure> {
    let length = dotted_length(sql, slice);
    let parts: Vec<Identifier> = slice
        .get(..length)
        .unwrap_or_default()
        .iter()
        .filter_map(|token| identifier(sql, token))
        .collect();
    let start = slice.first().map_or(sql.len(), |token| token.start);
    let outside = || {
        outside_subset(
            sql,
            start,
            "a FROM relation that is not `<model>.<dataset>` or a CTE name",
        )
    };
    match parts.as_slice() {
        [name] => Ok((name.clone(), name.clone(), length)),
        [_, _] => {
            let [model, dataset] = <[Identifier; 2]>::try_from(parts).map_err(|_| outside())?;
            Ok((model, dataset, length))
        }
        _ => Err(outside()),
    }
}

/// The alias that starts `rest`, the tokens after the relation name, `[[AS] alias]`, and the
/// number of its tokens; `after` is the offset where the clause ends. A word of
/// [`RELATION_ENDS`] is never an alias.
fn relation_alias(
    sql: &str,
    rest: &[Token],
    after: usize,
) -> Result<(Option<Identifier>, usize), Failure> {
    match rest {
        [keyword, name, ..] if keyword.is_keyword(sql, "AS") => identifier(sql, name)
            .filter(|_| !is_relation_end(sql, name))
            .map(|alias| (Some(alias), 2))
            .ok_or_else(|| unparsable(sql, name.start, "expected an alias after AS")),
        [keyword] if keyword.is_keyword(sql, "AS") => {
            Err(unparsable(sql, after, "expected an alias after AS"))
        }
        [name, ..] if !is_relation_end(sql, name) => {
            Ok(identifier(sql, name).map_or((None, 0), |alias| (Some(alias), 1)))
        }
        _ => Ok((None, 0)),
    }
}

/// Whether `token` is a word of [`RELATION_ENDS`].
pub(super) fn is_relation_end(sql: &str, token: &Token) -> bool {
    RELATION_ENDS.iter().any(|word| token.is_keyword(sql, word))
}

/// The identifier `token` writes, regular or delimited.
pub(super) fn identifier(sql: &str, token: &Token) -> Option<Identifier> {
    let text = token.text(sql);
    match token.kind {
        TokenKind::Word => Identifier::regular(text),
        TokenKind::QuotedIdentifier => text
            .get(1..text.len().saturating_sub(1))
            .and_then(|inner| Identifier::delimited(&inner.replace("\"\"", "\""))),
        _ => None,
    }
}

//! The `SELECT` items: their expression, alias and kind (E1-4 "SELECT items", E1-4.8,
//! `EQRY-13`).

use std::ops::Range;

use menura_contracts::normalize_unquoted_identifier;
use menura_model::expression::{Expression, Identifier, Reference};

use super::expression::{SqlExpression, parse_expression};
use super::grouping_calls::GroupingCalls;
use super::lexer::Token;
use super::position::{Failure, missing_alias, outside_subset, unparsable};
use super::qualified::{ExposedNames, check_one_relation, check_qualified};
use super::relation::identifier;
use super::shape::{contents, contents_reading, references};
use menura_representations::grouping::GroupingItem;

/// A `SELECT` item as written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct SelectItem {
    /// Its expression.
    pub(super) expression: SqlExpression,
    /// Its alias, when written with `AS`.
    pub(super) alias: Option<Identifier>,
    /// For `*` or `<name>.*`, the name that qualifies it, if any (SQN-2.4). Its expression is
    /// then the `EQRY-05` of `*` over a model relation, until the item is expanded.
    pub(super) star: Option<Star>,
}

/// The relations a `*` item reads (SQN-2.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Star {
    /// `*`: every relation of `FROM`.
    All,
    /// `<name>.*`: the relation with that exposed name.
    Of(Identifier),
}

impl Star {
    /// Whether the item reads the relation with the exposed name `name`, as `same` compares names.
    pub(super) fn reads(
        &self,
        name: &Identifier,
        same: impl Fn(&Identifier, &Identifier) -> bool,
    ) -> bool {
        match self {
            Self::All => true,
            Self::Of(qualifier) => same(qualifier, name),
        }
    }
}

/// What a `SELECT` item is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ItemKind {
    /// A plain field reference: a dimension.
    Field(Reference),
    /// A scalar expression over fields: a dimension.
    Scalar,
    /// `AGG(metric)` alone: a metric reference.
    Metric(Reference),
    /// A scalar expression over `AGG(…)` terms: an inline metric.
    MetricExpression,
    /// A scalar expression over scalar subqueries and literals, without field references or
    /// `AGG(…)` terms (SQN-4.2): `GROUP BY` does not list it.
    Subquery,
    /// A scalar expression over `GROUPING (…)` terms and literals: a grouping item (SQG-3.2).
    Grouping,
    /// A scalar expression over literals alone, without field references, `AGG(…)` terms or
    /// scalar subqueries, until `GROUP BY` is checked (SQN-4.2): then a `GROUP BY` key, of
    /// kind [`ItemKind::Scalar`], when `GROUP BY` lists it or the block is unaggregated, and a
    /// constant column, of kind [`ItemKind::MetricExpression`], otherwise.
    Constant,
}

impl ItemKind {
    /// Whether the item is an aggregated one, a metric.
    pub(super) fn is_aggregated(&self) -> bool {
        matches!(self, Self::Metric(_) | Self::MetricExpression)
    }

    /// Whether `GROUP BY` must list the item in an aggregated block: a field reference or a
    /// scalar expression over fields (E1-4.7). A subquery item (SQN-4.2) and a grouping item
    /// (SQG-3.2) are neither.
    pub(super) fn is_grouped(&self) -> bool {
        matches!(self, Self::Field(_) | Self::Scalar)
    }

    /// Whether `GROUP BY` may list the item: an item `GROUP BY` must list, or a constant one
    /// (SQN-4.2), which `GROUP BY ALL`, a position or an equal expression make a key.
    pub(super) fn is_key_candidate(&self) -> bool {
        self.is_grouped() || matches!(self, Self::Constant)
    }
}

/// Reads the `SELECT` item made of the tokens `range`: `expression [AS alias]`.
///
/// # Errors
///
/// `EQRY-05` for a malformed alias, or an expression that does not parse or is outside the
/// subset. `*` and `<name>.*` are read as items to expand (SQN-2.4).
pub(super) fn select_item(
    sql: &str,
    tokens: &[Token],
    range: Range<usize>,
    end: usize,
) -> Result<SelectItem, Failure> {
    let slice = tokens.get(range.clone()).unwrap_or_default();
    if let Some(item) = star_item(sql, slice, range.clone()) {
        return Ok(item);
    }
    let (expression_range, alias_token) = match slice {
        [.., keyword, name] if slice.len() >= 3 && keyword.is_keyword(sql, "AS") => {
            (range.start..range.end.saturating_sub(2), Some(name))
        }
        _ => (range, None),
    };
    let expression = parse_expression(sql, tokens, expression_range, end)?;
    Ok(SelectItem {
        expression,
        alias: alias_token.map(|token| alias(sql, token)).transpose()?,
        star: None,
    })
}

/// The item `*` or `<name>.*` that `slice`, the tokens `range`, writes, if it writes one: its
/// expression is the `EQRY-05` of `*` over a model relation (SQN-2.4).
fn star_item(sql: &str, slice: &[Token], range: Range<usize>) -> Option<SelectItem> {
    let (qualifier, star) = match slice {
        [star] if star.is_symbol('*') => (Star::All, star),
        [name, dot, star] if dot.is_symbol('.') && star.is_symbol('*') => {
            (Star::Of(identifier(sql, name)?), star)
        }
        _ => return None,
    };
    let start = slice.first().map_or(star.start, |first| first.start);
    let failure = outside_subset(sql, start, "SELECT * over a model relation");
    Some(SelectItem {
        expression: SqlExpression {
            parsed: Err(failure),
            tokens: range,
            start,
            text: sql.get(start..star.end).unwrap_or_default().to_owned(),
            literal_offsets: Vec::new(),
            long_reference: None,
            grouping_calls: GroupingCalls::default(),
        },
        alias: None,
        star: Some(qualifier),
    })
}

/// The identifier `token` written after `AS`.
fn alias(sql: &str, token: &Token) -> Result<Identifier, Failure> {
    identifier(sql, token).ok_or_else(|| unparsable(sql, token.start, "expected an alias after AS"))
}

/// The kind of `item`; `joined` holds the exposed names of a query with a join.
///
/// # Errors
///
/// The E1-4.12 failure of its expression; `EQRY-05` for an aggregate function or
/// `USER_ATTRIBUTE`; in a query with a join, for an unqualified reference (SQJ-2.4) or a
/// non-aggregated item that reads two relations (SQJ-2.6); for an item that mixes field
/// references with `AGG(…)` terms (E1-4.8); then `EQRY-13` for an item that is not a plain
/// field reference and has no alias (SQJ-2.8).
pub(super) fn item_kind(
    sql: &str,
    item: &SelectItem,
    joined: Option<&ExposedNames>,
    subqueries: Option<&str>,
) -> Result<ItemKind, Failure> {
    let expression = &item.expression;
    let tree = expression.tree()?;
    let found = contents_reading(tree, subqueries);
    if let Some(construct) = found.unsupported {
        return Err(outside_subset(sql, expression.start, construct));
    }
    if !expression.grouping_calls.is_empty() {
        return grouping_item_kind(sql, item);
    }
    if let Some(names) = joined {
        check_qualified(sql, expression, tree)?;
        if !found.aggregates() {
            check_one_relation(sql, expression, tree, names)?;
        }
    }
    if found.aggregates() && found.field_reference {
        return Err(outside_subset(
            sql,
            expression.start,
            &format!(
                "the SELECT item `{}`, which mixes field references with AGG(…) terms,",
                expression.text
            ),
        ));
    }
    let kind = match (tree, found.aggregates()) {
        (Expression::MetricAggregate(reference), _) => ItemKind::Metric(reference.clone()),
        (_, true) => ItemKind::MetricExpression,
        _ if found.subquery && !found.field_reference => ItemKind::Subquery,
        (Expression::Reference(reference), false) => ItemKind::Field(reference.clone()),
        (_, false) if !found.field_reference => ItemKind::Constant,
        (_, false) => ItemKind::Scalar,
    };
    if item.alias.is_none() && !matches!(kind, ItemKind::Field(_)) {
        return Err(missing_alias(sql, expression.start, &expression.text));
    }
    Ok(kind)
}

/// The kind of `item`, which calls `GROUPING (…)`: a grouping item (SQG-3.2).
///
/// # Errors
///
/// `EQRY-05` when it also reads a field or an `AGG(…)` term (SQG-3.4, SQG-4.1), before E1-4.8;
/// then `EQRY-13` without its alias.
fn grouping_item_kind(sql: &str, item: &SelectItem) -> Result<ItemKind, Failure> {
    let expression = &item.expression;
    let tree = expression.tree()?;
    let reads_input = contents(tree).aggregated.metric
        || references(tree)
            .into_iter()
            .any(|reference| GroupingItem::placeholder_index(reference).is_none());
    if reads_input {
        return Err(outside_subset(
            sql,
            expression.start,
            &format!(
                "the SELECT item `{}`, which calls GROUPING (…) and also reads a field or an \
                 AGG(…) term,",
                expression.text
            ),
        ));
    }
    if item.alias.is_none() {
        return Err(missing_alias(sql, expression.start, &expression.text));
    }
    Ok(ItemKind::Grouping)
}

/// The output name of an item: its alias as written, or else the name of its field reference
/// (E1-5.1).
pub(super) fn output_identifier<'item>(
    item: &'item SelectItem,
    kind: &'item ItemKind,
) -> Option<&'item Identifier> {
    item.alias.as_ref().or(match kind {
        ItemKind::Field(reference) => Some(&reference.name),
        _ => None,
    })
}

/// The name `identifier` as E0D-1.1 compares it: upper case when regular, exact when
/// delimited.
pub(super) fn comparison_name(identifier: &Identifier) -> String {
    if identifier.is_delimited() {
        identifier.text().to_owned()
    } else {
        normalize_unquoted_identifier(identifier.text())
    }
}

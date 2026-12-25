//! `SELECT *` and `<name>.*` over derived tables and CTE references: each expands to the
//! columns of its relations, in order (SQN-2.4). Over a model relation it stays `EQRY-05`.

use menura_contracts::normalize_unquoted_identifier;
use menura_model::expression::{Expression, Identifier, Reference};

use crate::sql::expression::SqlExpression;
use crate::sql::grouping_calls::GroupingCalls;
use crate::sql::items::SelectItem;

/// One relation of `FROM`, as `*` reads it: its exposed name as written and, for a derived
/// table or a CTE reference, the output names of its columns, in order.
pub(super) struct StarRelation {
    /// Its exposed name, as written.
    pub(super) name: Identifier,
    /// The output names of its columns; `None` for a model relation.
    pub(super) columns: Option<Vec<Identifier>>,
}

/// `items` with each `*` and `<name>.*` over relations that all have known columns replaced by
/// one reference per column, qualified by its relation's exposed name.
pub(super) fn expanded(items: Vec<SelectItem>, relations: &[StarRelation]) -> Vec<SelectItem> {
    let mut result = Vec::with_capacity(items.len());
    for item in items {
        let Some(qualifier) = &item.star else {
            result.push(item);
            continue;
        };
        let read: Vec<&StarRelation> = relations
            .iter()
            .filter(|relation| qualifier.reads(&relation.name, same_name))
            .collect();
        if read.is_empty() || read.iter().any(|relation| relation.columns.is_none()) {
            result.push(item);
            continue;
        }
        for relation in read {
            for column in relation.columns.iter().flatten() {
                result.push(column_item(&item.expression, &relation.name, column));
            }
        }
    }
    result
}

/// The item that reads `column` of the relation named `relation`, written where `star` is.
fn column_item(star: &SqlExpression, relation: &Identifier, column: &Identifier) -> SelectItem {
    let reference = Reference {
        qualifier: Some(relation.clone()),
        name: column.clone(),
    };
    SelectItem {
        expression: SqlExpression {
            parsed: Ok(Expression::Reference(reference)),
            tokens: star.tokens.clone(),
            start: star.start,
            text: format!("{}.{}", relation.text(), column.text()),
            literal_offsets: Vec::new(),
            long_reference: None,
            grouping_calls: GroupingCalls::default(),
        },
        alias: None,
        star: None,
    }
}

/// Whether `left` and `right` name the same relation under the upper-case mapping (SQJ-2.3).
fn same_name(left: &Identifier, right: &Identifier) -> bool {
    key(left) == key(right)
}

/// The name `identifier` as E0D-1.1 compares it.
fn key(identifier: &Identifier) -> String {
    if identifier.is_delimited() {
        identifier.text().to_owned()
    } else {
        normalize_unquoted_identifier(identifier.text())
    }
}

/// The output names of `items`, in order: an alias, or else the name of a reference; an item
/// with neither, which E1 rejects (`EQRY-13`), has none.
pub(super) fn output_names(items: &[SelectItem]) -> Vec<Identifier> {
    items
        .iter()
        .filter_map(|item| {
            item.alias.clone().or_else(|| match item.expression.tree() {
                Ok(Expression::Reference(reference)) => Some(reference.name.clone()),
                _ => None,
            })
        })
        .collect()
}

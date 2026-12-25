//! `GROUP BY`: the non-aggregated `SELECT` items, by expression or position, or `ALL` (E1-4
//! "GROUP BY", E1-4.7, E1-4.11), with the grouping elements of SQG-2 (SQG-4.1 step 5).

use menura_model::expression::Expression;
use menura_representations::grouping::{GroupingSet, GroupingSets, MAXIMUM_GROUPING_SETS};

use super::expression::SqlExpression;
use super::group_elements::{GroupElement, GroupEntry, Grouping};
use super::grouping_sets::{ElementSets, KeyedEntry, count, grouping_sets};
use super::items::{ItemKind, SelectItem, comparison_name};
use super::position::{Failure, outside_subset};

/// A `SELECT` item with its kind and its comparison key (E1-4.11).
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct CheckedItem {
    /// The item as written.
    pub(super) item: SelectItem,
    /// Its kind.
    pub(super) kind: ItemKind,
    /// The tree its expression is compared by.
    pub(super) key: Option<Expression>,
}

/// The `SELECT` items, in order.
pub(super) type Items = [CheckedItem];

/// The grouping of a checked `GROUP BY`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct CheckedGrouping {
    /// The grouping sets, in their order (SQG-2.3): one for `GROUP BY ALL`, plain keys, or no
    /// `GROUP BY`.
    pub(super) sets: Vec<GroupingSet>,
    /// Whether `GROUP BY` has a grouping element of SQG-2: `ROLLUP`, `CUBE`, `GROUPING SETS`
    /// or `( )`.
    pub(super) has_elements: bool,
}

impl CheckedGrouping {
    /// The grouping sets of the query tree: these sets when `GROUP BY` has a grouping element
    /// (SQG-2) or one of `items` is a grouping item (SQG-3.3); `None` otherwise, so that a query
    /// without either is compiled as E1-4 states (SQG-1).
    pub(super) fn into_tree_sets(self, items: &[CheckedItem]) -> Option<GroupingSets> {
        let has_items = items
            .iter()
            .any(|checked| checked.kind == ItemKind::Grouping);
        if self.has_elements || has_items {
            GroupingSets::new(self.sets)
        } else {
            None
        }
    }
}

/// Checks `grouping` against `items` (E1-4.11 step 5, SQG-4.1) and gives its grouping sets.
///
/// # Errors
///
/// In this order: for each element in text order, a construct outside the subset (SQG-2.5),
/// then each key that has an E1-4.12 failure, calls `GROUPING (…)`, is a position outside the
/// items or of an item that is not non-aggregated, or writes no non-aggregated item
/// (`EQRY-05`, SQG-2.1, E1-4.7); then more than 64 grouping sets (`EQRY-05`, SQG-2.4); then the
/// first non-aggregated item that no element lists (E1-4.7).
pub(super) fn check_grouping(
    sql: &str,
    grouping: &Grouping,
    items: &Items,
    key: &dyn Fn(&SqlExpression) -> Option<Expression>,
) -> Result<CheckedGrouping, Failure> {
    let elements = match grouping {
        Grouping::None => Vec::new(),
        Grouping::All => vec![ElementSets::one(all_keys(items))],
        Grouping::Elements(elements) => elements
            .iter()
            .map(|element| element_sets(sql, element, items, key))
            .collect::<Result<_, _>>()?,
    };
    let number = count(&elements);
    if number > MAXIMUM_GROUPING_SETS as u128 {
        let offset = first_offset(grouping);
        return Err(outside_subset(
            sql,
            offset,
            &format!("a GROUP BY of {number} grouping sets, more than {MAXIMUM_GROUPING_SETS},"),
        ));
    }
    let mut grouped = vec![false; items.len()];
    for element in &elements {
        for keyed in element.keys() {
            if let Some(flag) = grouped.get_mut(keyed.position) {
                *flag = true;
            }
        }
    }
    let ungrouped = items
        .iter()
        .zip(&grouped)
        .find(|(checked, grouped)| checked.kind.is_grouped() && !**grouped);
    if let Some((CheckedItem { item, .. }, _)) = ungrouped {
        return Err(outside_subset(
            sql,
            item.expression.start,
            &format!(
                "the non-aggregated SELECT item `{}`, which GROUP BY does not list,",
                item.expression.text
            ),
        ));
    }
    let has_elements = match grouping {
        Grouping::Elements(elements) => elements
            .iter()
            .any(|element| !matches!(element, GroupElement::Key(_))),
        Grouping::None | Grouping::All => false,
    };
    Ok(CheckedGrouping {
        sets: grouping_sets(&elements),
        has_elements,
    })
}

/// Every non-aggregated item, the keys of `GROUP BY ALL` (SQG-2.6).
fn all_keys(items: &Items) -> Vec<KeyedEntry> {
    items
        .iter()
        .enumerate()
        .filter(|(_, checked)| checked.kind.is_key_candidate())
        .map(|(position, checked)| KeyedEntry {
            position,
            written: checked.item.expression.text.clone(),
        })
        .collect()
}

/// The offset of the first element of `grouping`, where a bound failure is located (SQG-2.4).
fn first_offset(grouping: &Grouping) -> usize {
    let Grouping::Elements(elements) = grouping else {
        return 0;
    };
    elements
        .iter()
        .find_map(|element| match element {
            GroupElement::Key(entry) => Some(entry_offset(entry)),
            GroupElement::Rollup(entries) | GroupElement::Cube(entries) => {
                entries.first().map(entry_offset)
            }
            GroupElement::Sets(sets) => sets.iter().flatten().next().map(entry_offset),
            GroupElement::Empty | GroupElement::Outside(_) => None,
        })
        .unwrap_or(0)
}

/// The offset of the first byte of `entry`.
fn entry_offset(entry: &GroupEntry) -> usize {
    match entry {
        GroupEntry::Position { offset, .. } => *offset,
        GroupEntry::Expression(expression) => expression.start,
    }
}

/// The sets `element` stands for, its keys resolved to items.
fn element_sets(
    sql: &str,
    element: &GroupElement,
    items: &Items,
    key: &dyn Fn(&SqlExpression) -> Option<Expression>,
) -> Result<ElementSets, Failure> {
    let keyed = |entries: &[GroupEntry]| {
        entries
            .iter()
            .map(|entry| keyed_entry(sql, entry, items, key))
            .collect::<Result<Vec<_>, _>>()
    };
    Ok(match element {
        GroupElement::Outside(failure) => return Err(failure.clone()),
        GroupElement::Key(entry) => ElementSets::one(keyed(std::slice::from_ref(entry))?),
        GroupElement::Rollup(entries) => ElementSets::Rollup(keyed(entries)?),
        GroupElement::Cube(entries) => ElementSets::Cube(keyed(entries)?),
        GroupElement::Sets(sets) => ElementSets::Listed(
            sets.iter()
                .map(|set| keyed(set))
                .collect::<Result<_, _>>()?,
        ),
        GroupElement::Empty => ElementSets::one(Vec::new()),
    })
}

/// The item that `entry` lists, with the key as written.
fn keyed_entry(
    sql: &str,
    entry: &GroupEntry,
    items: &Items,
    key: &dyn Fn(&SqlExpression) -> Option<Expression>,
) -> Result<KeyedEntry, Failure> {
    let position = grouped_item(sql, entry, items, key)?;
    let written = match entry {
        GroupEntry::Position { position, .. } => position.to_string(),
        GroupEntry::Expression(expression) => expression.text.clone(),
    };
    Ok(KeyedEntry { position, written })
}

/// The index of the non-aggregated item that `entry` lists.
fn grouped_item(
    sql: &str,
    entry: &GroupEntry,
    items: &Items,
    key: &dyn Fn(&SqlExpression) -> Option<Expression>,
) -> Result<usize, Failure> {
    match entry {
        GroupEntry::Position { position, offset } => {
            let index = usize::try_from(*position)
                .ok()
                .and_then(|position| position.checked_sub(1))
                .filter(|&index| index < items.len());
            let Some(index) = index else {
                return Err(outside_subset(
                    sql,
                    *offset,
                    &format!(
                        "GROUP BY position {position}, outside the {} SELECT items,",
                        items.len()
                    ),
                ));
            };
            if items
                .get(index)
                .is_some_and(|checked| !checked.kind.is_key_candidate())
            {
                return Err(outside_subset(
                    sql,
                    *offset,
                    &format!("GROUP BY position {position}, an aggregated item,"),
                ));
            }
            Ok(index)
        }
        GroupEntry::Expression(expression) => {
            expression.tree()?;
            if !expression.grouping_calls.is_empty() {
                return Err(outside_subset(
                    sql,
                    expression.start,
                    "GROUPING (…) in GROUP BY",
                ));
            }
            non_aggregated_match(key(expression).as_ref(), items).ok_or_else(|| {
                outside_subset(
                    sql,
                    expression.start,
                    &format!(
                        "the GROUP BY entry `{}`, which is not a non-aggregated SELECT item,",
                        expression.text
                    ),
                )
            })
        }
    }
}

/// The index of the non-aggregated item whose comparison key is `key` (E1-4.11). Never by
/// output name.
pub(super) fn non_aggregated_match(key: Option<&Expression>, items: &Items) -> Option<usize> {
    let key = key?;
    items
        .iter()
        .position(|checked| checked.kind.is_key_candidate() && checked.key.as_ref() == Some(key))
}

/// The name of an expression that is one unqualified identifier, as E0D-1.1 compares it.
pub(super) fn bare_name(expression: &SqlExpression) -> Option<String> {
    match expression.tree().ok()? {
        Expression::Reference(reference) if reference.qualifier.is_none() => {
            Some(comparison_name(&reference.name))
        }
        _ => None,
    }
}

/// `items` with each constant item (SQN-4.2) a `GROUP BY` key when `is_key` holds for its
/// position, and a constant column otherwise: an expression over no `AGG(…)` term.
pub(super) fn resolve_constants(items: &mut [CheckedItem], is_key: impl Fn(usize) -> bool) {
    for (position, checked) in items.iter_mut().enumerate() {
        if matches!(checked.kind, ItemKind::Constant) {
            checked.kind = if is_key(position) {
                ItemKind::Scalar
            } else {
                ItemKind::MetricExpression
            };
        }
    }
}

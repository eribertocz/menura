//! Joins on conditions other than key equalities. A dialect that joins on any condition writes
//! them in `ON`; one that joins only on equalities (E6-7) reads the other relation by a
//! `CROSS JOIN`, or by a join on the equalities alone, and keeps the matching pairs with
//! `WHERE`, which gives the same rows of an inner join.

use crate::dialect::Dialect;

/// The clauses that join `relation` (`table AS alias`) on `condition`, then keep the rows
/// where `filter` holds, when there is one.
pub(crate) fn condition_join(
    dialect: &dyn Dialect,
    relation: &str,
    condition: &str,
    filter: Option<&str>,
) -> Vec<String> {
    if dialect.joins_on_any_condition() {
        let mut clauses = vec![format!("JOIN {relation} ON {condition}")];
        clauses.extend(filter.map(|filter| format!("WHERE {filter}")));
        return clauses;
    }
    let kept = match filter {
        Some(filter) => format!("WHERE ({condition}) AND {filter}"),
        None => format!("WHERE {condition}"),
    };
    vec![format!("CROSS JOIN {relation}"), kept]
}

/// The clauses that join `relation` (`table AS alias`) on the equalities `on` and the further
/// condition `extra`.
pub(crate) fn join_with_condition(
    dialect: &dyn Dialect,
    relation: &str,
    on: &str,
    extra: &str,
) -> Vec<String> {
    if dialect.joins_on_any_condition() {
        vec![format!("JOIN {relation} ON {on} AND {extra}")]
    } else {
        vec![format!("JOIN {relation} ON {on}"), format!("WHERE {extra}")]
    }
}

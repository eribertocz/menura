//! The references of a query with a join: each qualified by an exposed name (SQJ-2.4), and the
//! relations a dimension item reads (SQJ-2.6).

use menura_contracts::normalize_unquoted_identifier;
use menura_model::expression::{Expression, Reference};

use super::expression::SqlExpression;
use super::position::{Failure, outside_subset};
use super::shape::references;

/// The exposed names of the relations of a query with a join, after the upper-case mapping of
/// E0D-1.1, in `FROM` order (SQJ-2.3).
pub(super) type ExposedNames = [String];

/// `EQRY-05` at `expression` for its first reference, in written order, without a qualifier
/// (SQJ-2.4); a reference of more than two parts does not parse (E1-4.5).
pub(super) fn check_qualified(
    sql: &str,
    expression: &SqlExpression,
    tree: &Expression,
) -> Result<(), Failure> {
    match references(tree)
        .into_iter()
        .find(|reference| reference.qualifier.is_none())
    {
        Some(reference) => Err(outside_subset(
            sql,
            expression.start,
            &format!(
                "the unqualified reference `{}` in a query with a join",
                reference.name.text()
            ),
        )),
        None => Ok(()),
    }
}

/// `EQRY-05` at the non-aggregated item `expression` when it reads fields of two relations of
/// `names` (SQJ-2.6). A qualifier that names no relation reads none: E2 reports it.
pub(super) fn check_one_relation(
    sql: &str,
    expression: &SqlExpression,
    tree: &Expression,
    names: &ExposedNames,
) -> Result<(), Failure> {
    let mut read: Vec<String> = references(tree)
        .into_iter()
        .filter_map(qualifier_name)
        .filter(|name| names.contains(name))
        .collect();
    read.sort();
    read.dedup();
    if read.len() > 1 {
        return Err(outside_subset(
            sql,
            expression.start,
            &format!(
                "the SELECT item `{}`, which reads fields of two relations,",
                expression.text
            ),
        ));
    }
    Ok(())
}

/// The qualifier of `reference` after the upper-case mapping, delimited or not (SQJ-2.3).
fn qualifier_name(reference: &Reference) -> Option<String> {
    reference
        .qualifier
        .as_ref()
        .map(|qualifier| normalize_unquoted_identifier(qualifier.text()))
}

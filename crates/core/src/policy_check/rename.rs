//! The column references of a row-policy predicate renamed from base fields to summary fields,
//! as E5-3.5a maps them, so that the check of E5-6.1 can compare a summary chain with the chain
//! of the `Scan` it replaced.

use menura_model::expression::{Expression, Identifier};

/// Renames, in place, every unqualified column reference of `expression` that `rename` maps,
/// to a delimited reference to the new name, the form E5-3.5a writes.
pub(super) fn rename_references(
    expression: &mut Expression,
    rename: &impl Fn(&str) -> Option<String>,
) {
    if let Expression::Reference(reference) = expression {
        if reference.qualifier.is_none()
            && let Some(name) =
                rename(reference.name.text()).and_then(|new| Identifier::delimited(&new))
        {
            reference.name = name;
        }
        return;
    }
    for child in expression.children_mut() {
        rename_references(child, rename);
    }
}

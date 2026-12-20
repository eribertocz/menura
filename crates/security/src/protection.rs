//! How one dataset is protected, so that two datasets over the same `source` can be compared
//! (SCY-3.1a, SCY-5.1.8).
//!
//! Protection belongs to the dataset: its access mode and roles, the source columns its own
//! `fields` restrict, and its row policies. Two datasets over the same `source` are protected
//! the same way exactly when their protections are equal.

use std::collections::{BTreeMap, BTreeSet};

use crate::access::{AccessMode, DatasetAccess};
use crate::restrictions::restrict;
use crate::role::Role;

/// The protection of one dataset that is not a summary (SCY-5.1.8). `Column` identifies a source
/// column; the caller chooses it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatasetProtection<Column> {
    /// The access mode, with the set of its roles.
    access: AccessProtection,
    /// Each source column the dataset's own `fields` protect, with the roles it is restricted
    /// to.
    columns: BTreeMap<Column, BTreeSet<Role>>,
    /// The row policies, in the order written.
    row_policies: Vec<RowPolicyProtection>,
}

/// The access of a dataset as protection compares it: the mode and the set of its roles. A
/// dataset without `access` counts as its own mode (SCY-5.1.8).
#[derive(Debug, Clone, PartialEq, Eq)]
enum AccessProtection {
    /// No `access`: the dataset is inaccessible (SCY-3.0).
    Missing,
    /// `mode: authenticated`.
    Authenticated,
    /// `mode: roles`, with the set of `access.roles`.
    Roles(BTreeSet<Role>),
    /// `mode: internal`.
    Internal,
}

/// One row policy as protection compares it: its `condition` text, `roles` and
/// `exempt_roles`, with `name` and `id` aside (SCY-5.1.8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RowPolicyProtection {
    /// The text of `condition`, as written.
    condition: String,
    /// The set of `roles`; `None` when absent.
    roles: Option<BTreeSet<Role>>,
    /// The set of `exempt_roles`; `None` when absent.
    exempt_roles: Option<BTreeSet<Role>>,
}

impl RowPolicyProtection {
    /// The protection of a row policy with this `condition` text, `roles` and `exempt_roles`.
    #[must_use]
    pub fn new(condition: &str, roles: Option<&[Role]>, exempt_roles: Option<&[Role]>) -> Self {
        Self {
            condition: condition.to_owned(),
            roles: roles.map(role_set),
            exempt_roles: exempt_roles.map(role_set),
        }
    }
}

impl<Column: Ord + Clone> DatasetProtection<Column> {
    /// The protection of a dataset read with `access`, `None` when it has none, whose field
    /// named `name` reads the source columns `columns_of(name)`, and whose row policies are
    /// `row_policies`, in the order written.
    ///
    /// A source column read by a field named in an `access.fields` item is restricted to the
    /// roles of that item, and to the intersection of the roles of every item that reaches it
    /// (SCY-3.1a, SCY-5.1.8). Only the columns of the named fields are protected.
    ///
    /// ```
    /// use std::collections::BTreeSet;
    /// use menura_security::{AccessMode, DatasetAccess, DatasetProtection, FieldRestriction, Role};
    ///
    /// let restricted = |field: &str| DatasetAccess {
    ///     mode: AccessMode::Roles(vec![Role::new("analyst"), Role::new("admin")]),
    ///     fields: vec![FieldRestriction { names: vec![field.to_owned()], roles: vec![Role::new("admin")] }],
    /// };
    /// let columns_of = |field: &str| match field {
    ///     "cost" | "unit_cost" => BTreeSet::from(["COST"]),
    ///     _ => BTreeSet::new(),
    /// };
    /// let sales = DatasetProtection::new(Some(&restricted("cost")), columns_of, Vec::new());
    /// let copy = DatasetProtection::new(Some(&restricted("unit_cost")), columns_of, Vec::new());
    /// let mirror = DatasetProtection::new(None, columns_of, Vec::new());
    /// assert_eq!(sales, copy);
    /// assert_ne!(sales, mirror);
    /// ```
    #[must_use]
    pub fn new(
        access: Option<&DatasetAccess>,
        columns_of: impl Fn(&str) -> BTreeSet<Column>,
        row_policies: Vec<RowPolicyProtection>,
    ) -> Self {
        let mut columns = BTreeMap::new();
        for item in access.iter().flat_map(|access| &access.fields) {
            let roles = role_set(&item.roles);
            for name in &item.names {
                for column in columns_of(name) {
                    restrict(&mut columns, &column, &roles);
                }
            }
        }
        Self {
            access: access.map_or(AccessProtection::Missing, |access| mode(&access.mode)),
            columns,
            row_policies,
        }
    }
}

/// The access mode of `mode`, with the set of its roles.
fn mode(mode: &AccessMode) -> AccessProtection {
    match mode {
        AccessMode::Authenticated => AccessProtection::Authenticated,
        AccessMode::Roles(roles) => AccessProtection::Roles(role_set(roles)),
        AccessMode::Internal => AccessProtection::Internal,
    }
}

/// The set of `roles`.
fn role_set(roles: &[Role]) -> BTreeSet<Role> {
    roles.iter().cloned().collect()
}

#[cfg(test)]
mod tests;

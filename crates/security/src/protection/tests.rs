//! Whether two datasets over the same `source` are protected the same way (SCY-5.1.8).

use std::collections::BTreeSet;

use super::{DatasetProtection, RowPolicyProtection};
use crate::access::{AccessMode, DatasetAccess, FieldRestriction};
use crate::role::Role;

fn roles(names: &[&str]) -> Vec<Role> {
    names.iter().map(|name| Role::new(name)).collect()
}

fn access(mode_roles: &[&str], fields: &[(&[&str], &[&str])]) -> DatasetAccess {
    DatasetAccess {
        mode: AccessMode::Roles(roles(mode_roles)),
        fields: fields
            .iter()
            .map(|(names, item_roles)| FieldRestriction {
                names: names.iter().map(|name| (*name).to_owned()).collect(),
                roles: roles(item_roles),
            })
            .collect(),
    }
}

/// `cost` and `unit_cost` read `COST`, `margin` reads `AMOUNT` and `COST`, `region` reads
/// `REGION`.
fn columns_of(field: &str) -> BTreeSet<&'static str> {
    match field {
        "cost" | "unit_cost" => BTreeSet::from(["COST"]),
        "margin" => BTreeSet::from(["AMOUNT", "COST"]),
        "region" => BTreeSet::from(["REGION"]),
        _ => BTreeSet::new(),
    }
}

fn protection(
    access: Option<&DatasetAccess>,
    policies: Vec<RowPolicyProtection>,
) -> DatasetProtection<&'static str> {
    DatasetProtection::new(access, columns_of, policies)
}

fn north(policy_roles: Option<&[Role]>) -> RowPolicyProtection {
    RowPolicyProtection::new("region = 'NORTH'", policy_roles, None)
}

#[test]
fn scy_5_1_8_equal_protection_under_other_names_and_role_orders() {
    let analyst = roles(&["analyst"]);
    let first = protection(
        Some(&access(&["analyst", "admin"], &[(&["cost"], &["admin"])])),
        vec![north(Some(&analyst))],
    );
    let second = protection(
        Some(&access(
            &["admin", "analyst"],
            &[(&["unit_cost"], &["admin"])],
        )),
        vec![north(Some(&analyst))],
    );
    assert_eq!(first, second);
}

#[test]
fn scy_5_1_8_access_mode_and_role_set_are_compared() {
    let roles_mode = access(&["analyst"], &[]);
    let other_roles = access(&["analyst", "admin"], &[]);
    let authenticated = DatasetAccess::granted_to_authenticated();
    assert_ne!(
        protection(Some(&roles_mode), Vec::new()),
        protection(Some(&other_roles), Vec::new())
    );
    assert_ne!(
        protection(Some(&roles_mode), Vec::new()),
        protection(Some(&authenticated), Vec::new())
    );
    assert_ne!(
        protection(None, Vec::new()),
        protection(Some(&authenticated), Vec::new())
    );
    assert_eq!(protection(None, Vec::new()), protection(None, Vec::new()));
}

#[test]
fn scy_5_1_8_restricted_columns_and_their_roles_are_compared() {
    let mode = ["analyst", "admin"];
    let cost_admin = protection(Some(&access(&mode, &[(&["cost"], &["admin"])])), Vec::new());
    let cost_analyst = protection(
        Some(&access(&mode, &[(&["cost"], &["analyst"])])),
        Vec::new(),
    );
    let margin_admin = protection(
        Some(&access(&mode, &[(&["margin"], &["admin"])])),
        Vec::new(),
    );
    let open = protection(Some(&access(&mode, &[])), Vec::new());
    assert_ne!(cost_admin, cost_analyst);
    assert_ne!(cost_admin, margin_admin);
    assert_ne!(cost_admin, open);
}

#[test]
fn scy_5_1_8_columns_reached_by_several_items_take_the_intersection() {
    let mode = ["analyst", "admin", "auditor"];
    let both = protection(
        Some(&access(
            &mode,
            &[
                (&["cost"], &["admin", "auditor"]),
                (&["unit_cost"], &["admin", "analyst"]),
            ],
        )),
        Vec::new(),
    );
    let single = protection(Some(&access(&mode, &[(&["cost"], &["admin"])])), Vec::new());
    assert_eq!(both, single);
}

#[test]
fn scy_5_1_8_row_policies_are_compared_item_by_item_without_names() {
    let analyst = roles(&["analyst"]);
    let admin = roles(&["admin"]);
    let all = RowPolicyProtection::new("TRUE", Some(&admin), None);
    let base = protection(None, vec![north(Some(&analyst)), all.clone()]);
    assert_eq!(
        base,
        protection(None, vec![north(Some(&analyst)), all.clone()])
    );
    assert_ne!(
        base,
        protection(None, vec![all.clone(), north(Some(&analyst))])
    );
    assert_ne!(
        base,
        protection(
            None,
            vec![
                RowPolicyProtection::new("region = 'SOUTH'", Some(&analyst), None),
                all.clone()
            ]
        )
    );
    assert_ne!(base, protection(None, vec![north(None), all.clone()]));
    assert_ne!(
        base,
        protection(
            None,
            vec![
                RowPolicyProtection::new("region = 'NORTH'", Some(&analyst), Some(&admin)),
                all
            ]
        )
    );
    assert_ne!(base, protection(None, vec![north(Some(&analyst))]));
}

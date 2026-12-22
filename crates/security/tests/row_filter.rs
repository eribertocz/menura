//! Row-policy evaluation for one dataset and one user (E4-6.2 to E4-6.4, E4-6.9, E4-6.9a,
//! SEC-3.4, SEC-3.5).

// `cfg(test)` marks the helpers as test code, where `expect` and `panic!` are allowed
// (clippy.toml).
#![cfg(test)]

mod support;

use menura_contracts::types::compiled_plan::InputDocument;
use menura_model::expression::Expression;
use menura_model::internal_model::Dataset;
use menura_security::{AdmittedSecurityContext, RowFilterError, row_access};
use support::policies::{
    and, attribute, boolean, dataset, equals, field, in_list, or, policy, region_policy, roles,
    team_policy, user,
};

/// The row filter `G AND R` that [`row_access`] computes for `dataset` and the user of
/// `context`.
fn row_filter(
    dataset: &Dataset,
    context: &AdmittedSecurityContext,
) -> Result<Option<Expression>, RowFilterError> {
    row_access(dataset, context).map(|access| access.map(|access| access.filter().clone()))
}

#[test]
fn e4_6_2_a_dataset_without_policies_has_no_row_filter() {
    let filter = row_filter(&dataset(Vec::new()), &user("[]", "{}"));
    assert_eq!(filter, Ok(None));
}

#[test]
fn e4_6_2_an_unscoped_policy_restricts_everyone_as_r() {
    let filter = row_filter(
        &dataset(vec![region_policy(None, None)]),
        &user(r#"["analyst"]"#, r#"{"region": "EU"}"#),
    );
    let condition = equals(field("region"), attribute("region"));
    assert_eq!(filter, Ok(Some(and(boolean(true), condition))));
}

#[test]
fn e4_6_2_unscoped_policies_are_combined_with_and() {
    let filter = row_filter(
        &dataset(vec![region_policy(None, None), team_policy(None)]),
        &user("[]", r#"{"region": "EU", "team": "north"}"#),
    );
    let region = equals(field("region"), attribute("region"));
    let team = equals(field("team"), attribute("team"));
    assert_eq!(filter, Ok(Some(and(boolean(true), and(region, team)))));
}

#[test]
fn e4_6_2_granting_role_scoped_policies_are_combined_with_or() {
    let filter = row_filter(
        &dataset(vec![
            region_policy(Some(roles(&["analyst"])), None),
            team_policy(Some(roles(&["manager"]))),
            policy("admin_scope", boolean(true), Some(roles(&["admin"])), None),
        ]),
        &user(
            r#"["analyst", "manager"]"#,
            r#"{"region": "EU", "team": "north"}"#,
        ),
    );
    let region = equals(field("region"), attribute("region"));
    let team = equals(field("team"), attribute("team"));
    assert_eq!(filter, Ok(Some(and(or(region, team), boolean(true)))));
}

#[test]
fn e4_6_2_only_the_granting_policy_of_two_role_scoped_policies_is_kept() {
    let filter = row_filter(
        &dataset(vec![
            region_policy(Some(roles(&["analyst"])), None),
            team_policy(Some(roles(&["manager"]))),
        ]),
        &user(r#"["analyst"]"#, r#"{"region": "EU"}"#),
    );
    let region = equals(field("region"), attribute("region"));
    assert_eq!(filter, Ok(Some(and(region, boolean(true)))));
}

#[test]
fn e4_6_3_an_exemption_removes_only_that_policy() {
    let filter = row_filter(
        &dataset(vec![
            region_policy(None, Some(roles(&["auditor"]))),
            team_policy(None),
        ]),
        &user(r#"["auditor"]"#, r#"{"team": "north"}"#),
    );
    let team = equals(field("team"), attribute("team"));
    assert_eq!(filter, Ok(Some(and(boolean(true), team))));
}

#[test]
fn e4_6_3_an_exemption_from_every_role_scoped_policy_makes_g_true() {
    let filter = row_filter(
        &dataset(vec![
            region_policy(Some(roles(&["analyst"])), Some(roles(&["auditor"]))),
            policy(
                "team_scope",
                equals(field("team"), attribute("team")),
                Some(roles(&["manager"])),
                Some(roles(&["auditor"])),
            ),
        ]),
        &user(r#"["auditor"]"#, "{}"),
    );
    assert_eq!(filter, Ok(Some(and(boolean(true), boolean(true)))));
}

#[test]
fn e4_6_4_no_granting_policy_is_the_constant_false() {
    let filter = row_filter(
        &dataset(vec![region_policy(Some(roles(&["analyst"])), None)]),
        &user(r#"["manager"]"#, "{}"),
    );
    assert_eq!(filter, Ok(Some(and(boolean(false), boolean(true)))));
}

#[test]
fn e4_6_9a_a_list_attribute_is_kept_as_the_single_item_of_in() {
    let condition = in_list(field("region"), attribute("regions"), false);
    let filter = row_filter(
        &dataset(vec![policy("regions_scope", condition.clone(), None, None)]),
        &user("[]", r#"{"regions": ["EU", "US"]}"#),
    );
    assert_eq!(filter, Ok(Some(and(boolean(true), condition))));
}

#[test]
fn e4_6_9a_an_empty_list_attribute_is_present_with_in_and_not_in() {
    for negated in [false, true] {
        let condition = in_list(field("region"), attribute("regions"), negated);
        let filter = row_filter(
            &dataset(vec![policy("regions_scope", condition.clone(), None, None)]),
            &user("[]", r#"{"regions": []}"#),
        );
        assert_eq!(filter, Ok(Some(and(boolean(true), condition))));
    }
}

#[test]
fn sec_3_5_attribute_values_never_appear_in_the_row_filter() {
    let filter = row_filter(
        &dataset(vec![region_policy(None, None)]),
        &user("[]", r#"{"region": "SECRET-REGION"}"#),
    )
    .expect("a row filter")
    .expect("a policy");
    assert!(!format!("{filter:?}").contains("SECRET-REGION"));
}

#[test]
fn sec_3_4_an_applicable_policy_with_an_absent_attribute_is_esec_02() {
    let filter = row_filter(
        &dataset(vec![region_policy(Some(roles(&["analyst"])), None)]),
        &user(r#"["analyst"]"#, "{}"),
    );
    assert_eq!(
        filter,
        Err(RowFilterError::MissingAttribute {
            attribute: "region".to_owned()
        })
    );
}

#[test]
fn e4_6_9_exempt_and_non_granting_policies_never_fail() {
    let filter = row_filter(
        &dataset(vec![
            region_policy(None, Some(roles(&["auditor"]))),
            team_policy(Some(roles(&["manager"]))),
        ]),
        &user(r#"["auditor"]"#, "{}"),
    );
    assert_eq!(filter, Ok(Some(and(boolean(false), boolean(true)))));
}

#[test]
fn e4_6_9_the_first_missing_attribute_in_policy_then_appearance_order_is_reported() {
    let both = and(
        equals(field("team"), attribute("team")),
        equals(field("region"), attribute("region")),
    );
    let filter = row_filter(
        &dataset(vec![
            policy("first_scope", both, None, None),
            policy("second_scope", attribute("regions"), None, None),
        ]),
        &user("[]", "{}"),
    );
    assert_eq!(
        filter,
        Err(RowFilterError::MissingAttribute {
            attribute: "team".to_owned()
        })
    );
}

#[test]
fn e4_6_9_esec_02_is_located_at_the_attributes_and_names_only_the_attribute() {
    let error = row_filter(&dataset(vec![region_policy(None, None)]), &user("[]", "{}"))
        .expect_err("a missing attribute");
    let diagnostic = error.to_diagnostic().expect("a specification diagnostic");
    assert_eq!(diagnostic.code, "ESEC-02");
    let location = diagnostic.location.expect("a location");
    assert_eq!(location.document, InputDocument::SecurityContext);
    assert_eq!(location.pointer, "/attributes");
    assert!(diagnostic.message.contains("`region`"));
    for hidden in ["region_scope", "ORDERS", "main.orders", "="] {
        assert!(!diagnostic.message.contains(hidden), "{hidden}");
    }
}

#[test]
fn e4_6_2_a_policy_without_a_parsed_condition_is_an_internal_error() {
    let mut unparsed = region_policy(None, None);
    unparsed.condition = None;
    let error =
        row_filter(&dataset(vec![unparsed]), &user("[]", "{}")).expect_err("an unparsed condition");
    assert!(matches!(error, RowFilterError::UnparsedCondition { .. }));
    assert!(error.to_diagnostic().is_none());
}

#[test]
fn e4_6_9_the_policy_first_by_name_reports_its_missing_attribute() {
    let filter = row_filter(
        &dataset(vec![
            policy(
                "beta_scope",
                equals(field("region"), attribute("region")),
                None,
                None,
            ),
            policy(
                "alpha_scope",
                equals(field("team"), attribute("team")),
                None,
                None,
            ),
        ]),
        &user("[]", "{}"),
    );
    assert_eq!(
        filter,
        Err(RowFilterError::MissingAttribute {
            attribute: "team".to_owned()
        })
    );
}

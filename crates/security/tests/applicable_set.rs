//! The applicable set and the explained policies of one dataset for one user, computed
//! together with the row filter (E4-6.13).

// `cfg(test)` marks the helpers as test code, where `expect` and `panic!` are allowed
// (clippy.toml).
#![cfg(test)]

mod support;

use menura_model::internal_model::{Dataset, RowPolicy};
use menura_security::{AdmittedSecurityContext, row_access};
use support::policies::{dataset, region_policy, roles, team_policy, user};

/// The names of the applicable set and of the explained policies of `dataset` for `context`.
fn policy_sets(dataset: &Dataset, context: &AdmittedSecurityContext) -> (Vec<String>, Vec<String>) {
    let access = row_access(dataset, context)
        .expect("a row access")
        .expect("a dataset with policies");
    let names =
        |policies: &[&RowPolicy]| policies.iter().map(|policy| policy.name.clone()).collect();
    (names(access.applicable()), names(access.explained()))
}

#[test]
fn e4_6_13_no_grant_applicable_set_holds_only_the_policies_without_roles() {
    let dataset = dataset(vec![
        region_policy(Some(roles(&["manager"])), None),
        team_policy(None),
    ]);
    let (applicable, explained) = policy_sets(&dataset, &user("[\"analyst\"]", r#"{"team": "a"}"#));
    assert_eq!(applicable, vec!["team_scope".to_owned()]);
    assert_eq!(
        explained,
        vec!["region_scope".to_owned(), "team_scope".to_owned()]
    );
}

#[test]
fn e4_6_13_with_a_grant_the_explained_policies_are_the_applicable_set() {
    let dataset = dataset(vec![
        region_policy(Some(roles(&["manager"])), None),
        team_policy(Some(roles(&["analyst"]))),
    ]);
    let (applicable, explained) = policy_sets(&dataset, &user("[\"analyst\"]", r#"{"team": "a"}"#));
    assert_eq!(applicable, vec!["team_scope".to_owned()]);
    assert_eq!(explained, applicable);
}

#[test]
fn e4_6_13_an_exempt_policy_is_in_neither_set() {
    let dataset = dataset(vec![
        region_policy(None, Some(roles(&["auditor"]))),
        team_policy(None),
    ]);
    let (applicable, explained) = policy_sets(&dataset, &user("[\"auditor\"]", r#"{"team": "a"}"#));
    assert_eq!(applicable, vec!["team_scope".to_owned()]);
    assert_eq!(explained, applicable);
}

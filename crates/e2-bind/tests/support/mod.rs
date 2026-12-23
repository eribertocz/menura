//! Shared fixtures of the tests of E2.

#![allow(dead_code, reason = "each test file uses part of the shared fixtures")]

pub(crate) mod model;
pub(crate) mod query;
pub(crate) mod sql;

use menura_e2_bind::{AuthorizedQuery, BindCode, BindError, resolve_and_authorize};
use menura_representations::query_tree::QueryTree;
use menura_security::AuthorizationIndex;

/// Runs rows 3–9 on `tree` for a user holding `roles`.
pub(crate) fn run(tree: &QueryTree, roles: &[&str]) -> Result<AuthorizedQuery, BindError> {
    run_against(tree, &model::model(), roles)
}

/// Runs rows 3–9 on `tree` against `model` for a user holding `roles`.
pub(crate) fn run_against(
    tree: &QueryTree,
    model: &menura_model::internal_model::InternalModel,
    roles: &[&str],
) -> Result<AuthorizedQuery, BindError> {
    let index = AuthorizationIndex::new(model);
    resolve_and_authorize(tree, model, &index, &query::user(roles))
}

/// The authorization decisions E2 takes on `tree` for a user holding `roles` (E2-4.7).
pub(crate) fn decisions(
    tree: &QueryTree,
    roles: &[&str],
) -> Vec<menura_representations::bound_query::AuthorizationDecision> {
    let model = model::model();
    let index = AuthorizationIndex::new(&model);
    menura_e2_bind::authorization_decisions(tree, &model, &index, &query::user(roles))
}

/// The code and pointer of the first error of `tree` for a user holding `roles`.
pub(crate) fn first_error(tree: &QueryTree, roles: &[&str]) -> (BindCode, String) {
    match run(tree, roles) {
        Err(BindError::Diagnostic(diagnostic)) => {
            (diagnostic.code, diagnostic.location.pointer().to_owned())
        }
        other => panic!("expected a diagnostic, got {other:?}"),
    }
}

/// The whole diagnostic of `tree` for a user holding `roles`.
pub(crate) fn diagnostic(tree: &QueryTree, roles: &[&str]) -> menura_e2_bind::BindDiagnostic {
    match run(tree, roles) {
        Err(BindError::Diagnostic(diagnostic)) => diagnostic,
        other => panic!("expected a diagnostic, got {other:?}"),
    }
}

/// Runs E2 end to end on `tree` against `model` for a user holding `roles`.
pub(crate) fn bind_query(
    tree: &QueryTree,
    model: &menura_model::internal_model::InternalModel,
    roles: &[&str],
) -> Result<menura_representations::bound_query::BoundQuery, BindError> {
    let index = AuthorizationIndex::new(model);
    menura_e2_bind::bind(tree, model, &index, &query::user(roles))
}

/// The diagnostic of `bind` on `tree` against `model` for a user holding `roles`.
pub(crate) fn bind_diagnostic(
    tree: &QueryTree,
    model: &menura_model::internal_model::InternalModel,
    roles: &[&str],
) -> menura_e2_bind::BindDiagnostic {
    match bind_query(tree, model, roles) {
        Err(BindError::Diagnostic(diagnostic)) => diagnostic,
        other => panic!("expected a diagnostic, got {other:?}"),
    }
}

/// The code and pointer of the first error of `bind`.
pub(crate) fn bind_error(
    tree: &QueryTree,
    model: &menura_model::internal_model::InternalModel,
    roles: &[&str],
) -> (BindCode, String) {
    let diagnostic = bind_diagnostic(tree, model, roles);
    (diagnostic.code, diagnostic.location.pointer().to_owned())
}

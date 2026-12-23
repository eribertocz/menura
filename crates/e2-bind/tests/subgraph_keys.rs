//! E2-4.2 and E2-4.8: a relationship is in the authorized subgraph, and can be named in a path,
//! only when the keys of both of its ends are readable, and a relationship is named by one part.

// `cfg(test)` marks the helpers as test code, where `expect` and `panic!` are allowed
// (clippy.toml).
#![cfg(test)]

mod support;

use menura_e2_bind::{BindCode, BindError, resolve_and_authorize};
use menura_model::internal_model::{GraphEdge, InternalModel};
use menura_representations::query_tree::{QueryTree, QueryTreeParts};

use support::model::{model_with, name};
use support::query::{dimension, path, tree, user};

const ANALYST: &[&str] = &["analyst"];
const ADMIN: &[&str] = &["admin"];
const PATH_POINTER: &str = "/query/nonportable_extensions/0/data/paths/0";

/// The model of the shared fixtures with `CUSTOMERS_BY_UNIT_COST`, from `CUSTOMERS` to
/// `ORDERS`: its `from` key `CUSTOMER_ID` is readable by everyone, its `to` key `UNIT_COST` only
/// by admin.
fn model_with_a_restricted_to_key() -> InternalModel {
    model_with(|parts| {
        let mut reversed = parts
            .relationships
            .iter()
            .find(|relationship| relationship.name == name("ORDERS_BY_UNIT_COST"))
            .expect("the fixture relationship")
            .clone();
        reversed.name = name("CUSTOMERS_BY_UNIT_COST");
        reversed.from = name("CUSTOMERS");
        reversed.to = name("ORDERS");
        reversed.from_columns = vec![name("CUSTOMER_ID")];
        reversed.to_columns = vec![name("UNIT_COST")];
        parts.relationships.push(reversed);
        // The model looks relationships up by name in a sorted list.
        parts
            .relationships
            .sort_by(|left, right| left.name.cmp(&right.name));
        parts.graph.edges.push(GraphEdge {
            relationship: name("CUSTOMERS_BY_UNIT_COST"),
            from: name("CUSTOMERS"),
            to: name("ORDERS"),
            one_to_one: false,
        });
    })
}

fn region_of_orders() -> QueryTree {
    tree(
        vec![dimension(0, "orders.region")],
        vec![],
        QueryTreeParts::default(),
    )
}

fn one_path(from: &str, to: &str, relationship: &str) -> QueryTree {
    let parts = QueryTreeParts {
        paths: vec![path(PATH_POINTER, from, to, &[relationship])],
        ..QueryTreeParts::default()
    };
    tree(vec![dimension(0, "customers.region")], vec![], parts)
}

#[test]
fn e2_4_8_the_authorized_subgraph_excludes_a_relationship_whose_to_key_is_restricted() {
    let model = model_with_a_restricted_to_key();
    let restricted = name("CUSTOMERS_BY_UNIT_COST");
    let analyst =
        resolve_and_authorize(&region_of_orders(), &model, &user(ANALYST)).expect("authorized");
    assert!(!analyst.subgraph().relationships().contains(&restricted));
    let admin =
        resolve_and_authorize(&region_of_orders(), &model, &user(ADMIN)).expect("authorized");
    assert!(admin.subgraph().relationships().contains(&restricted));
}

#[test]
fn e2_4_8_a_relationship_named_with_two_parts_is_not_found() {
    let query = one_path("orders", "customers", "orders.orders_to_customers");
    let model = model_with(|_| {});
    match resolve_and_authorize(&query, &model, &user(ADMIN)) {
        Err(BindError::Diagnostic(diagnostic)) => {
            assert_eq!(diagnostic.code, BindCode::NameNotFound);
            assert_eq!(diagnostic.location.pointer(), PATH_POINTER);
        }
        other => panic!("expected a diagnostic, got {other:?}"),
    }
}

//! E2-4.8: the authorized subgraph as a view of the user's roles over the model's index.

use std::sync::Arc;

use menura_model::internal_model::{GraphEdge, NormalizedName, RelationshipGraph, RoleName};

use super::subgraph::{AuthorizedSubgraph, DatasetRule, RelationshipRule, SubgraphIndex};

fn name(text: &str) -> NormalizedName {
    NormalizedName::new(text)
}

fn role(text: &str) -> RoleName {
    RoleName::new(text)
}

fn edge(relationship: &str, from: &str, to: &str) -> GraphEdge {
    GraphEdge {
        relationship: name(relationship),
        from: name(from),
        to: name(to),
        one_to_one: false,
    }
}

/// `ORDERS` (analyst or admin) to `CUSTOMERS` (everyone) and to `SECRETS` (admin);
/// `CUSTOMERS` to `CLOSED` (no one); the key of `ORDERS_BY_COST` is restricted to admin.
fn graph() -> RelationshipGraph {
    RelationshipGraph {
        edges: vec![
            edge("CUSTOMERS_TO_CLOSED", "CUSTOMERS", "CLOSED"),
            edge("ORDERS_BY_COST", "ORDERS", "CUSTOMERS"),
            edge("ORDERS_TO_CUSTOMERS", "ORDERS", "CUSTOMERS"),
            edge("ORDERS_TO_SECRETS", "ORDERS", "SECRETS"),
        ],
        ..RelationshipGraph::default()
    }
}

fn index() -> Arc<SubgraphIndex> {
    let datasets = [
        ("CLOSED", DatasetRule::Denied),
        ("CUSTOMERS", DatasetRule::Authenticated),
        (
            "ORDERS",
            DatasetRule::Roles(vec![role("admin"), role("analyst")]),
        ),
        ("SECRETS", DatasetRule::Roles(vec![role("admin")])),
    ]
    .map(|(dataset, rule)| (name(dataset), rule));
    let rule = |from: &str, to: &str, guards: Vec<Vec<RoleName>>| RelationshipRule {
        ends: Some((name(from), name(to))),
        guards,
    };
    let relationships = [
        (
            "CUSTOMERS_TO_CLOSED",
            rule("CUSTOMERS", "CLOSED", Vec::new()),
        ),
        (
            "ORDERS_BY_COST",
            rule("ORDERS", "CUSTOMERS", vec![vec![role("admin")]]),
        ),
        (
            "ORDERS_TO_CUSTOMERS",
            rule("ORDERS", "CUSTOMERS", Vec::new()),
        ),
        ("ORDERS_TO_SECRETS", rule("ORDERS", "SECRETS", Vec::new())),
    ]
    .map(|(relationship, rule)| (name(relationship), rule));
    Arc::new(SubgraphIndex::new(datasets, relationships, &graph()))
}

fn user(roles: &[&str]) -> AuthorizedSubgraph {
    AuthorizedSubgraph::of(index(), roles.iter().map(|held| role(held)))
}

fn names(found: impl Iterator<Item = impl AsRef<str>>) -> Vec<String> {
    found.map(|item| item.as_ref().to_owned()).collect()
}

#[test]
fn e2_4_8_a_dataset_is_authorized_by_its_rule() {
    let analyst = user(&["analyst"]);
    assert!(analyst.contains_dataset(&name("CUSTOMERS")));
    assert!(analyst.contains_dataset(&name("ORDERS")));
    assert!(!analyst.contains_dataset(&name("SECRETS")));
    assert!(!analyst.contains_dataset(&name("CLOSED")));
    assert!(!analyst.contains_dataset(&name("MISSING")));
    assert_eq!(analyst.datasets(), [name("CUSTOMERS"), name("ORDERS")]);
    assert!(!user(&[]).contains_dataset(&name("ORDERS")));
}

#[test]
fn e2_4_8_a_relationship_needs_both_ends_and_its_keys() {
    let analyst = user(&["analyst"]);
    assert_eq!(analyst.relationships(), [name("ORDERS_TO_CUSTOMERS")]);
    let admin = user(&["admin", "admin"]);
    assert_eq!(
        admin.relationships(),
        [
            name("ORDERS_BY_COST"),
            name("ORDERS_TO_CUSTOMERS"),
            name("ORDERS_TO_SECRETS"),
        ]
    );
    assert!(!admin.contains_relationship(&name("CUSTOMERS_TO_CLOSED")));
    assert!(!admin.contains_relationship(&name("MISSING")));
}

#[test]
fn e2_4_8_edges_are_read_through_the_index_when_authorized() {
    let graph = graph();
    let analyst = user(&["analyst"]);
    let leaving = analyst.leaving(&graph, &name("ORDERS"));
    assert_eq!(
        names(leaving.map(|edge| edge.relationship.as_str())),
        ["ORDERS_TO_CUSTOMERS"]
    );
    let admin = user(&["admin"]);
    let leaving = admin.leaving(&graph, &name("ORDERS"));
    assert_eq!(
        names(leaving.map(|edge| edge.relationship.as_str())),
        ["ORDERS_BY_COST", "ORDERS_TO_CUSTOMERS", "ORDERS_TO_SECRETS"]
    );
    assert_eq!(admin.leaving(&graph, &name("SECRETS")).count(), 0);
    assert_eq!(analyst.edges_of(&graph, &name("ORDERS_BY_COST")).count(), 0);
    let edges: Vec<&GraphEdge> = admin.edges_of(&graph, &name("ORDERS_BY_COST")).collect();
    assert_eq!(edges, [&edge("ORDERS_BY_COST", "ORDERS", "CUSTOMERS")]);
}

#[test]
fn e2_4_8_relationships_are_found_by_their_from_dataset() {
    let analyst = user(&["analyst"]);
    assert_eq!(
        names(
            analyst
                .relationships_from(&name("ORDERS"))
                .map(NormalizedName::as_str)
        ),
        ["ORDERS_TO_CUSTOMERS"]
    );
    assert_eq!(analyst.relationships_from(&name("CUSTOMERS")).count(), 0);
    let listed = AuthorizedSubgraph::new(Vec::new(), vec![name("ORDERS_TO_CUSTOMERS")]);
    assert!(listed.contains_relationship(&name("ORDERS_TO_CUSTOMERS")));
    assert_eq!(listed.relationships_from(&name("ORDERS")).count(), 0);
}

#[test]
fn e2_4_8_two_subgraphs_are_equal_when_they_authorize_the_same_objects() {
    let listed = AuthorizedSubgraph::over(
        &graph(),
        vec![name("ORDERS"), name("CUSTOMERS")],
        vec![name("ORDERS_TO_CUSTOMERS")],
    );
    assert_eq!(user(&["analyst"]), listed);
    assert_ne!(user(&["admin"]), listed);
    let without_relationships = AuthorizedSubgraph::over(
        &graph(),
        vec![name("ORDERS"), name("CUSTOMERS")],
        Vec::new(),
    );
    assert_ne!(without_relationships, listed);
    assert_eq!(
        AuthorizedSubgraph::default(),
        AuthorizedSubgraph::new(Vec::new(), Vec::new())
    );
    assert_eq!(
        format!("{listed:?}"),
        r#"AuthorizedSubgraph { datasets: [NormalizedName("CUSTOMERS"), NormalizedName("ORDERS")], relationships: [NormalizedName("ORDERS_TO_CUSTOMERS")] }"#
    );
}

//! The `E4-6.10` entries of the explanation (E4-6.13): one per row policy that the visible rows
//! of the visit roots take from another dataset, whose reason names every root that reaches it
//! once, and the temporal relationships followed on the way (E4-6.9, VAL-2.17).

// `cfg(test)` marks the helpers as test code, where `expect` and `panic!` are allowed
// (clippy.toml).
#![cfg(test)]

mod support;

use menura_contracts::types::common::Grain;
use menura_e4_plan::explanation;
use menura_model::explanation::{ExplanationEntry, Subject};
use menura_model::internal_model::{
    DeclaredAdditivity, InternalModel, Metric, NullHandling, RowPolicy, Selection, SemiAdditive,
    SnapshotAggregation, TemporalJoin,
};
use menura_representations::bound_query::{BoundQuery, BoundQueryParts};
use menura_representations::paths::{Branch, BranchKind, Branches, ComponentKey, JoinTree};
use support::propagation::{
    BILLED_TO, CUSTOMERS_TO_STORES, ORDERS_TO_CUSTOMERS, ORDERS_TO_WAREHOUSES, SHIPPED_TO,
    customers, home_branch, home_orders, linked_model, stores, warehouses, with_policies,
};
use support::{build_plan, field_path, metric, metric_reference, name, policy, query, user};

/// The policy of `CUSTOMERS` and `STORES`: the user's regions.
fn region_policy() -> RowPolicy {
    policy(
        "region_scope",
        "region IN (USER_ATTRIBUTE('regions'))",
        None,
        None,
    )
}

/// The chain `ORDERS` → `CUSTOMERS` → `STORES`, a policy on each of `CUSTOMERS` and `STORES`.
fn chain() -> InternalModel {
    linked_model(
        vec![
            with_policies(customers(), vec![region_policy()]),
            home_orders(),
            with_policies(stores(), vec![region_policy()]),
        ],
        &[ORDERS_TO_CUSTOMERS, CUSTOMERS_TO_STORES],
    )
}

/// A semi-additive metric of `ORDERS` without a population.
fn balance() -> Metric {
    let declared = SemiAdditive {
        over: field_path("ORDER_DATE"),
        entity: vec![field_path("REGION")],
        aggregation: SnapshotAggregation::Last(Selection::GlobalPeriod),
        nulls: NullHandling::Keep,
        snapshot_grain: Some(Grain::Month),
        population: None,
        missing: None,
        unexpected: None,
    };
    Metric {
        declared_additivity: Some(DeclaredAdditivity::SemiAdditive(declared)),
        ..metric("BALANCE", "SUM(orders.amount)", support::decimal_amount())
    }
}

/// [`chain`] with the metric [`balance`], and `CUSTOMERS_TO_STORES` temporal: it comes after
/// `CUSTOMERS`, so only the reason of `STORES` names it.
fn explained_model() -> InternalModel {
    with_temporal_stores(&chain())
}

/// `base` with the metric [`balance`], and `CUSTOMERS_TO_STORES` temporal.
fn with_temporal_stores(base: &InternalModel) -> InternalModel {
    let mut parts = base.parts().clone();
    parts.metrics.push(balance());
    parts
        .metrics
        .sort_by(|left, right| left.name.cmp(&right.name));
    for relationship in &mut parts.relationships {
        if relationship.name == name("CUSTOMERS_TO_STORES") {
            relationship.temporal = Some(TemporalJoin {
                from_time: name("STORE_ID"),
                population: name("ACTIVE"),
            });
        }
    }
    InternalModel::new(parts, base.hash().clone())
}

fn total_query() -> BoundQuery {
    query(
        Vec::new(),
        vec![metric_reference("TOTAL_AMOUNT", 0)],
        BoundQueryParts::default(),
    )
}

/// The query of the three roots: the plain metric `TOTAL_AMOUNT` and the semi-additive
/// `BALANCE`.
fn total_and_balance_query() -> BoundQuery {
    query(
        Vec::new(),
        vec![
            metric_reference("TOTAL_AMOUNT", 0),
            metric_reference("BALANCE", 1),
        ],
        BoundQueryParts::default(),
    )
}

fn branch(home: &str, kind: BranchKind, metric: usize) -> Branch {
    Branch {
        home: name(home),
        kind,
        components: vec![ComponentKey {
            metric,
            component: 0,
        }],
        join_tree: JoinTree::default(),
    }
}

/// The roots `CUSTOMERS`, then `ORDERS` twice: its plain branch and its semi-additive branch.
fn three_roots() -> Branches {
    Branches::new(vec![
        branch("ORDERS", BranchKind::Plain, 0),
        branch(
            "ORDERS",
            BranchKind::SemiAdditive {
                metric: name("BALANCE"),
            },
            1,
        ),
        branch("CUSTOMERS", BranchKind::Plain, 0),
    ])
    .expect("three branches")
}

/// The reasons of the `E4-6.10` entries, by dataset.
fn propagated(entries: &[ExplanationEntry]) -> Vec<(String, String)> {
    entries
        .iter()
        .filter(|entry| entry.code == "E4-6.10")
        .map(|entry| match &entry.subject {
            Subject::Policy { dataset, .. } => (dataset.as_str().to_owned(), entry.reason.clone()),
            other => panic!("an E4-6.10 entry about {other:?}"),
        })
        .collect()
}

#[test]
fn e4_6_13_each_propagated_policy_names_each_root_once_and_the_temporal_relationships() {
    let analyst = user(r#"["analyst"]"#, r#"{"regions": ["north"]}"#);
    let plan = build_plan(&home_branch(), &total_query(), &analyst, &chain()).expect("a plan");
    let entries = explanation(
        &plan,
        &three_roots(),
        &total_and_balance_query(),
        &explained_model(),
    )
    .expect("an explanation");
    let temporal = "; follows the temporal relationships CUSTOMERS_TO_STORES, through the \
                    versions that cover each row's time";
    assert_eq!(
        propagated(&entries),
        [
            (
                "STORES".to_owned(),
                format!(
                    "a row is visible only if its related rows of STORES are visible; reaches \
                     CUSTOMERS, ORDERS{temporal}"
                ),
            ),
            (
                "CUSTOMERS".to_owned(),
                "a row is visible only if its related rows of CUSTOMERS are visible; reaches ORDERS"
                    .to_owned(),
            ),
        ]
    );
}

#[test]
fn e4_6_13_the_temporal_relationships_are_found_once_per_pair_and_never_on_a_dead_end() {
    // Two relationships lead from ORDERS to CUSTOMERS, so the walk towards STORES reaches the
    // pair (CUSTOMERS, {}) twice and reuses what it found; WAREHOUSES, which has its own
    // policy, reaches no STORES.
    let planned = linked_model(
        vec![
            with_policies(customers(), vec![region_policy()]),
            home_orders(),
            with_policies(stores(), vec![region_policy()]),
            with_policies(
                warehouses(),
                vec![policy("known_warehouses", "warehouse_id > 0", None, None)],
            ),
        ],
        &[
            BILLED_TO,
            CUSTOMERS_TO_STORES,
            ORDERS_TO_WAREHOUSES,
            SHIPPED_TO,
        ],
    );
    let analyst = user(r#"["analyst"]"#, r#"{"regions": ["north"]}"#);
    let plan = build_plan(&home_branch(), &total_query(), &analyst, &planned).expect("a plan");
    let entries = explanation(
        &plan,
        &home_branch(),
        &total_query(),
        &with_temporal_stores(&planned),
    )
    .expect("an explanation");

    assert_eq!(
        propagated(&entries),
        [
            (
                "CUSTOMERS".to_owned(),
                "a row is visible only if its related rows of CUSTOMERS are visible; reaches ORDERS"
                    .to_owned(),
            ),
            (
                "WAREHOUSES".to_owned(),
                "a row is visible only if its related rows of WAREHOUSES are visible; reaches \
                 ORDERS"
                    .to_owned(),
            ),
            (
                "STORES".to_owned(),
                "a row is visible only if its related rows of STORES are visible; reaches \
                 ORDERS; follows the temporal relationships CUSTOMERS_TO_STORES, through the \
                 versions that cover each row's time"
                    .to_owned(),
            ),
        ]
    );
}

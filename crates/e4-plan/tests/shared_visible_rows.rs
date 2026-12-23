//! Shared visible rows: a joined `Scan` reads the visible rows of its dataset, and the visible
//! rows of a dataset are one node per pair (D, A), A being the chain datasets on its cycle
//! (E4-6.5c).

// `cfg(test)` marks the helpers as test code, where `expect` and `panic!` are allowed
// (clippy.toml).
#![cfg(test)]

mod support;

use menura_representations::bound_query::BoundQueryParts;
use menura_representations::logical_plan::{Operation, PlanNode};
use menura_representations::paths::QueryElement;
use support::joins::{joined_branches, joined_dimension, path};
use support::plan::{node, predicate};
use support::propagation::{
    CUSTOMERS_TO_STORES, ORDERS_TO_CUSTOMERS, ORDERS_TO_WAREHOUSES, STORE_OWNER,
    WAREHOUSES_TO_STORES, across, analyst, customers, home_branch, home_orders, linked_model,
    outline, plan_of, region_policy, semi_join_relationships, stores, warehouses, with_policies,
};
use support::{build_plan, metric_reference, query, tree};

/// `TOTAL_AMOUNT` by `CUSTOMERS.TEAM`, through one join, with policies on `CUSTOMERS` and
/// `STORES`.
fn joined_team_plan() -> PlanNode {
    let model = linked_model(
        vec![
            with_policies(customers(), vec![region_policy()]),
            home_orders(),
            with_policies(stores(), vec![region_policy()]),
        ],
        &[ORDERS_TO_CUSTOMERS, CUSTOMERS_TO_STORES],
    );
    let branches = joined_branches(
        1,
        vec![path(
            QueryElement::Dimension(0),
            vec![across(ORDERS_TO_CUSTOMERS)],
        )],
    );
    build_plan(
        &branches,
        &query(
            vec![joined_dimension("CUSTOMERS", "TEAM", None, 0)],
            vec![metric_reference("TOTAL_AMOUNT", 0)],
            BoundQueryParts::default(),
        ),
        &analyst(),
        &model,
    )
    .expect("a plan")
}

#[test]
fn e4_6_5c_a_joined_scan_reads_the_visible_rows_of_its_dataset() {
    let plan = joined_team_plan();

    let Operation::Join { right, .. } = node(&plan, "Join").operation() else {
        panic!("not a Join");
    };
    assert_eq!(
        outline(right),
        concat!(
            "SemiJoin CUSTOMERS_TO_STORES on J1.STORE_ID=STORE_ID ",
            "all(Scan STORES [STORE_ID]) ",
            "visible(RowPolicy(Scan STORES [REGION, STORE_ID])) ",
            "over(RowPolicy(Scan CUSTOMERS [J1.CUSTOMER_ID, ",
            "J1.REGION, J1.STORE_ID, J1.TEAM]))"
        )
    );
    assert_eq!(
        predicate(node(right, "RowPolicy")),
        &tree(r#""J1.REGION" IN (USER_ATTRIBUTE('regions')) AND TRUE"#)
    );
    assert_eq!(semi_join_relationships(&plan), ["ORDERS_TO_CUSTOMERS"]);
}

#[test]
fn e4_6_5c_the_visible_rows_of_a_dataset_differ_with_the_chain_datasets_on_its_cycle() {
    // STORES is reached through CUSTOMERS, with A = {CUSTOMERS, STORES}, and through
    // WAREHOUSES, with A = {STORES}: two pairs (D, A), so two visible-row nodes. Only the
    // second follows STORE_OWNER back to CUSTOMERS, which the first has on its chain.
    let model = linked_model(
        vec![
            with_policies(customers(), vec![region_policy()]),
            home_orders(),
            with_policies(stores(), vec![region_policy()]),
            warehouses(),
        ],
        &[
            ORDERS_TO_CUSTOMERS,
            CUSTOMERS_TO_STORES,
            STORE_OWNER,
            ORDERS_TO_WAREHOUSES,
            WAREHOUSES_TO_STORES,
        ],
    );
    let plan = plan_of(&home_branch(), &model, &analyst());

    assert_eq!(
        outline(node(&plan, "SemiJoin")),
        concat!(
            "SemiJoin ORDERS_TO_WAREHOUSES on WAREHOUSE_ID=WAREHOUSE_ID ",
            "all(Scan WAREHOUSES [WAREHOUSE_ID]) ",
            "visible(SemiJoin WAREHOUSES_TO_STORES on STORE_ID=STORE_ID ",
            "all(Scan STORES [STORE_ID]) ",
            "visible(SemiJoin STORE_OWNER on OWNER_ID=CUSTOMER_ID ",
            "all(Scan CUSTOMERS [CUSTOMER_ID]) ",
            "visible(RowPolicy(Scan CUSTOMERS [CUSTOMER_ID, REGION])) ",
            "over(RowPolicy(Scan STORES [OWNER_ID, REGION, STORE_ID]))) ",
            "over(Scan WAREHOUSES [STORE_ID, WAREHOUSE_ID])) ",
            "over(SemiJoin ORDERS_TO_CUSTOMERS on CUSTOMER_ID=CUSTOMER_ID ",
            "all(Scan CUSTOMERS [CUSTOMER_ID]) ",
            "visible(SemiJoin CUSTOMERS_TO_STORES on STORE_ID=STORE_ID ",
            "all(Scan STORES [STORE_ID]) ",
            "visible(RowPolicy(Scan STORES [REGION, STORE_ID])) ",
            "over(RowPolicy(Scan CUSTOMERS [CUSTOMER_ID, REGION, STORE_ID]))) ",
            "over(Scan ORDERS [AMOUNT, CUSTOMER_ID, WAREHOUSE_ID]))"
        )
    );
}

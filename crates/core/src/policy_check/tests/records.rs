//! The check against the rewrites E5 recorded (E5-6.1 (3), (3a)): plans E5 never produces,
//! built by hand.

use menura_e5_optimize::RewriteRule;

use super::{
    aggregate, applied, branch, check, customers, joined_branch, orders_scan, planned, predicate,
    row_policy, semi_join, stitch, visible_orders,
};

/// The home rows of `ORDERS` under a `RowPolicy` with the constant `FALSE` grant, alone.
fn folded_orders() -> super::PlanNode {
    row_policy(orders_scan(), "ORDERS", predicate(false, "REGION"))
}

#[test]
fn e5_6_1_only_the_home_scan_of_a_folded_branch_loses_its_semi_joins() {
    let joined = |granted: bool| semi_join(customers(granted), "J.CUSTOMER_ID");
    let planned = joined_branch(
        visible_orders(orders_scan(), "REGION", "CUSTOMER_ID", false),
        joined(false),
    );
    let folded_at = [applied(RewriteRule::FoldConstants, &[0, 0, 0])];
    let kept = joined_branch(folded_orders(), joined(false));
    assert!(check(&planned, &kept, &folded_at));
    let joined_folded = joined_branch(folded_orders(), customers(false));
    assert!(
        !check(&planned, &joined_folded, &folded_at),
        "the joined Scan lost its SemiJoin, though its grant is FALSE too"
    );
    assert!(
        !check(&planned, &kept, &[]),
        "no E5-3.6 record names the folded branch"
    );
}

#[test]
fn e5_6_1_a_used_join_dropped_without_a_record_fails() {
    let without_join = aggregate(visible_orders(orders_scan(), "REGION", "CUSTOMER_ID", true));
    assert!(!check(&planned(true), &without_join, &[]));
    let elsewhere = [applied(RewriteRule::RemoveUnusedJoins, &[0, 0])];
    assert!(
        !check(&planned(true), &without_join, &elsewhere),
        "the record names a node that is not the Join"
    );
}

#[test]
fn e5_6_1_a_branch_dropped_without_a_merge_record_fails() {
    let rows = || visible_orders(orders_scan(), "REGION", "CUSTOMER_ID", true);
    let planned = stitch(vec![branch(rows()), branch(rows())]);
    let merged = stitch(vec![branch(rows())]);
    assert!(!check(&planned, &merged, &[]));
    let merged_at = [applied(RewriteRule::MergeScans, &[1])];
    assert!(check(&planned, &merged, &merged_at));
}

#[test]
fn e5_6_1_a_folded_branch_after_a_merge_is_found_in_the_plan_e4_built() {
    let rows = |granted: bool| visible_orders(orders_scan(), "REGION", "CUSTOMER_ID", granted);
    let planned = stitch(vec![
        branch(rows(true)),
        branch(rows(true)),
        branch(rows(false)),
    ]);
    let folded_without_join = aggregate(folded_orders());
    let optimized = stitch(vec![branch(rows(true)), folded_without_join]);
    let records = [
        applied(RewriteRule::MergeScans, &[1]),
        applied(RewriteRule::FoldConstants, &[1, 0, 0]),
    ];
    assert!(
        check(&planned, &optimized, &records),
        "the second branch of the output is the third of the plan E4 built"
    );
    let unmerged = [applied(RewriteRule::FoldConstants, &[1, 0, 0])];
    assert!(!check(&planned, &optimized, &unmerged));
}

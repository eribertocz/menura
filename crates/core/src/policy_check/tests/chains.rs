//! The chains of the `Scan` nodes the output plan reads (E5-6.1 (1), (2), (3a), (4)) and the
//! failure of the check (E5-6.2).

use menura_e5_optimize::RewriteRule;
use menura_representations::logical_plan::Operation;

use super::{
    SUMMARY, aggregate, applied, branch, check, model, orders_scan, passes, planned, predicate,
    row_policy, scan, semi_join, visible_orders,
};
use crate::policy_check::{CheckedPlans, checked};
use crate::stop::Stop;

#[test]
fn e5_6_1_unchanged_chain_passes() {
    assert!(passes(&planned(true)));
    let without_join = aggregate(visible_orders(orders_scan(), "REGION", "CUSTOMER_ID", true));
    let removed = [applied(RewriteRule::RemoveUnusedJoins, &[0])];
    assert!(
        check(&planned(true), &without_join, &removed),
        "E5-3.1 drops a Join with its chain"
    );
    let wider_scan = scan("ORDERS", &["AMOUNT", "CUSTOMER_ID", "REGION"]);
    let merged = branch(visible_orders(wider_scan, "REGION", "CUSTOMER_ID", true));
    assert!(
        passes(&merged),
        "E5-3.4 widens the home Scan under the same chain"
    );
    let summary = scan(SUMMARY, &["S_CUSTOMER", "S_REGION"]);
    let summary_branch = branch(visible_orders(summary, "S_REGION", "S_CUSTOMER", true));
    assert!(
        passes(&summary_branch),
        "E5-3.5 maps the chain onto the summary"
    );
}

#[test]
fn e5_6_1_folded_branch_keeps_its_row_policy_alone() {
    let folded_at = [applied(RewriteRule::FoldConstants, &[0, 0, 0])];
    let folded = branch(row_policy(
        orders_scan(),
        "ORDERS",
        predicate(false, "REGION"),
    ));
    assert!(check(&planned(false), &folded, &folded_at));
    let granted = branch(row_policy(
        orders_scan(),
        "ORDERS",
        predicate(true, "REGION"),
    ));
    assert!(
        !check(&planned(true), &granted, &folded_at),
        "only a FALSE grant folds"
    );
}

#[test]
fn e5_6_1_folded_summary_keeps_its_mapped_row_policy_alone() {
    let folded_at = [applied(RewriteRule::FoldConstants, &[0, 0, 0])];
    let summary = scan(SUMMARY, &["S_CUSTOMER", "S_REGION"]);
    let mapped = branch(row_policy(
        summary.clone(),
        "ORDERS",
        predicate(false, "S_REGION"),
    ));
    assert!(
        check(&planned(false), &mapped, &folded_at),
        "E5-3.5, then E5-3.6 folds the summary branch"
    );
    let unmapped = branch(row_policy(summary, "ORDERS", predicate(false, "REGION")));
    assert!(
        !check(&planned(false), &unmapped, &folded_at),
        "the folded RowPolicy still reads a base field"
    );
}

#[test]
fn e5_6_1_removed_policy_fails() {
    let without_policy = branch(semi_join(orders_scan(), "CUSTOMER_ID"));
    assert!(!passes(&without_policy));
    let without_any = branch(orders_scan());
    assert!(!passes(&without_any));
}

#[test]
fn e5_6_1_semijoin_removed_fails() {
    let without_semi_join = branch(row_policy(
        orders_scan(),
        "ORDERS",
        predicate(true, "REGION"),
    ));
    assert!(!passes(&without_semi_join));
}

#[test]
fn e5_6_1_reordered_chain_fails() {
    let reordered = branch(row_policy(
        semi_join(orders_scan(), "CUSTOMER_ID"),
        "ORDERS",
        predicate(true, "REGION"),
    ));
    assert!(!passes(&reordered));
}

#[test]
fn e5_6_1_orphan_policy_node_fails() {
    let rows = visible_orders(orders_scan(), "REGION", "CUSTOMER_ID", true);
    let Operation::Aggregate { input, .. } = planned(true).operation().clone() else {
        panic!("an Aggregate");
    };
    let over_join = aggregate(row_policy(*input, "ORDERS", predicate(true, "REGION")));
    assert!(!passes(&over_join), "a RowPolicy above a Join");
    let over_aggregate = row_policy(aggregate(rows), "ORDERS", predicate(true, "REGION"));
    assert!(!passes(&over_aggregate), "a RowPolicy above an Aggregate");
}

#[test]
fn e5_6_1_summary_chain_unmapped_fails() {
    let summary = || scan(SUMMARY, &["S_CUSTOMER", "S_REGION"]);
    let unmapped_policy = branch(visible_orders(summary(), "REGION", "S_CUSTOMER", true));
    assert!(
        !passes(&unmapped_policy),
        "the RowPolicy reads a base field"
    );
    let unmapped_key = branch(visible_orders(summary(), "S_REGION", "CUSTOMER_ID", true));
    assert!(!passes(&unmapped_key), "the SemiJoin keys a base field");
    let lost_semi_join = branch(row_policy(summary(), "ORDERS", predicate(true, "S_REGION")));
    assert!(!passes(&lost_semi_join), "the SemiJoin is dropped");
}

#[test]
fn e5_6_2_internal_before_e6() {
    let without_policy = branch(semi_join(orders_scan(), "CUSTOMER_ID"));
    let mut generated = false;
    let plans = CheckedPlans {
        planned: &planned(true),
        optimized: &without_policy,
        records: &[],
    };
    let result = checked(plans, &model(), || {
        generated = true;
        Ok(())
    });
    assert!(!generated, "no E6 check runs after the check fails");
    let Err(stop @ Stop::Internal(_)) = result else {
        panic!("an internal error");
    };
    let diagnostic = stop.into_diagnostic();
    assert_eq!(diagnostic.code, "E_INTERNAL");
    assert_eq!(diagnostic.location, None);
    assert!(diagnostic.message.contains("stage E5"));
}

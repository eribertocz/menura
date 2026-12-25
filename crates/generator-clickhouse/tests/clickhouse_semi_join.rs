//! Tests of the `SemiJoin` steps of policy propagation in `ClickHouse`: the steps of visible
//! rows shared by several `SemiJoin` nodes are written once (E4-6.5c, E6-4.12).

// `cfg(test)` marks the helpers as test code, where `expect` and `panic!` are allowed
// (clippy.toml).
#[cfg(test)]
mod support;

use std::sync::Arc;

use menura_model::internal_model::NormalizedName;
use menura_representations::logical_plan::{JoinCondition, Operation, PlanNode, SemiJoinOperation};
use menura_representations::names::ColumnName;
use menura_representations::non_empty::NonEmpty;
use support::{from_model, generate_propagation, orders_scan, policy, query, scan_fields};

/// The `SemiJoin` of `input` along `ORDERS_CUSTOMER` by `CUSTOMER_ID`, against the visible rows
/// `visible`, shared, with the schema of `input`.
#[cfg(test)]
fn shared_semi_join(input: PlanNode, visible: &Arc<PlanNode>) -> PlanNode {
    let schema = input.schema().clone();
    PlanNode::new(
        Operation::SemiJoin(SemiJoinOperation::new(
            input,
            NormalizedName::new("ORDERS_CUSTOMER"),
            NonEmpty::one(JoinCondition {
                left: ColumnName::new("CUSTOMER_ID"),
                right: ColumnName::new("CUSTOMER_ID"),
            }),
            None,
            scan_fields("CUSTOMERS", &["CUSTOMER_ID"]),
            Arc::clone(visible),
        )),
        schema,
        from_model("/semantic_model/0/relationships/0"),
    )
    .expect("a valid plan node")
}

#[test]
fn e4_6_5c_the_steps_of_shared_visible_rows_are_written_once() {
    let visible = Arc::new(policy(
        scan_fields("CUSTOMERS", &["CUSTOMER_ID", "REGION"]),
        "REGION = 'north'",
    ));
    let inner = shared_semi_join(orders_scan(), &visible);
    let outer = shared_semi_join(inner, &visible);

    let sql = generate_propagation(&outer, &query(&["ORDER_ID", "CUSTOMER_ID"], &[]))
        .expect("SQL")
        .sql;
    assert_eq!(sql.matches("'north'").count(), 1, "{sql}");
}

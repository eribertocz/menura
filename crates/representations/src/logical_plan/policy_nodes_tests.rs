//! Unit tests of the row-policy nodes of the logical plan: `SemiJoin` (E4-3.4) and
//! `RowPolicy` (E4-3.17), recognized by kind (E4-6.11).

use super::test_kinds::kind_of;
use super::tests::{query_origin, region_schema, scan};
use super::{
    JoinCondition, JoinKind, Operation, PlanNode, PolicyNames, RowPolicyOperation,
    SemiJoinOperation,
};
use crate::names::{ColumnName, ColumnPrefix};
use crate::non_empty::NonEmpty;
use crate::test_support::{in_model, name, true_literal};

#[test]
fn e4_3_2_e4_3_4_join_and_semi_join_keep_their_relationships() {
    let join = PlanNode::new(
        Operation::Join {
            left: Box::new(scan("ORDERS")),
            right: Box::new(scan("CUSTOMERS")),
            relationship: name("ORDERS_TO_CUSTOMERS"),
            kind: JoinKind::Left,
            on: NonEmpty::one(JoinCondition {
                left: ColumnName::new("customer_id"),
                right: ColumnName::new("ORDERS_TO_CUSTOMERS.customer_id"),
            }),
            temporal: None,
            right_prefix: ColumnPrefix::new("ORDERS_TO_CUSTOMERS."),
        },
        region_schema(),
        query_origin(),
    )
    .expect("a valid plan node");
    let semi_join = PlanNode::new(
        Operation::SemiJoin(SemiJoinOperation::new(
            join,
            name("CUSTOMERS_TO_REGIONS"),
            NonEmpty::one(JoinCondition {
                left: ColumnName::new("ORDERS_TO_CUSTOMERS.region_id"),
                right: ColumnName::new("region_id"),
            }),
            None,
            scan("REGIONS"),
            std::sync::Arc::new(scan("REGIONS")),
        )),
        region_schema(),
        in_model("/semantic_model/0/datasets/1/custom_extensions/0"),
    )
    .expect("a valid plan node");

    assert_eq!(semi_join.inputs().len(), 3);
    let join = semi_join.inputs().first().copied().expect("one input");
    assert_eq!(join.inputs().len(), 2);
    assert!(matches!(
        join.operation(),
        Operation::Join {
            kind: JoinKind::Left,
            ..
        }
    ));
}

#[test]
fn e4_3_17_row_policy_keeps_its_dataset_applicable_set_and_predicate() {
    let row_policy = PlanNode::new(
        Operation::RowPolicy(RowPolicyOperation::new(
            scan("ORDERS"),
            name("ORDERS"),
            PolicyNames {
                applicable: vec!["region_scope".to_owned()],
                explained: vec!["region_scope".to_owned()],
            },
            true_literal(),
        )),
        region_schema(),
        in_model("/semantic_model/0/datasets/0/custom_extensions/0"),
    )
    .expect("a valid plan node");
    let Operation::RowPolicy(operation) = row_policy.operation() else {
        panic!("a RowPolicy");
    };
    assert_eq!(operation.dataset(), &name("ORDERS"));
    assert_eq!(operation.policies(), ["region_scope".to_owned()]);
    assert_eq!(operation.predicate(), &true_literal());
    assert_eq!(row_policy.inputs().len(), 1);
    assert_eq!(kind_of(row_policy.operation()), "RowPolicy");
}

#[test]
fn e4_6_11_row_policy_nodes_are_recognized_by_kind_never_by_origin() {
    let origin = in_model("/semantic_model/0/datasets/0/custom_extensions/0");
    let policy = PlanNode::new(
        Operation::RowPolicy(RowPolicyOperation::new(
            scan("ORDERS"),
            name("ORDERS"),
            PolicyNames::default(),
            true_literal(),
        )),
        region_schema(),
        origin.clone(),
    )
    .expect("a valid plan node");
    let filter = PlanNode::new(
        Operation::Filter {
            input: Box::new(scan("ORDERS")),
            predicate: true_literal(),
        },
        region_schema(),
        origin,
    )
    .expect("a valid plan node");
    assert!(policy.is_row_policy_node());
    assert!(!filter.is_row_policy_node());
}

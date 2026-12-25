//! Unit tests of the schema each operation defines for its node (E4-3).

use menura_contracts::types::common::{Grain, LogicalType};
use menura_contracts::types::query::{Direction, NullsOrder, RankMethod};
use menura_model::expression::DateValue;

use super::tests::query_origin;
use super::{
    JoinCondition, JoinKind, NamedExpression, Operation, OutputSchema, PlanNode, PlanShapeError,
    RankColumn, SchemaColumn, SetOperator, SortItem, StitchColumn,
};
use crate::names::{ColumnName, ColumnPrefix};
use crate::non_empty::NonEmpty;
use crate::test_support::{name, true_literal};

/// A schema of text columns named `names`, in order.
fn schema(names: &[&str]) -> OutputSchema {
    OutputSchema::new(
        names
            .iter()
            .map(|text| SchemaColumn {
                name: ColumnName::new(text),
                logical_type: LogicalType::Text,
                nullable: true,
            })
            .collect(),
    )
}

/// A `Scan` of `dataset` that outputs the columns `names`.
fn scan(dataset: &str, names: &[&str]) -> PlanNode {
    PlanNode::new(
        Operation::Scan {
            dataset: name(dataset),
            row_identity: None,
        },
        schema(names),
        query_origin(),
    )
    .expect("a valid plan node")
}

/// The error of the node of `operation` and the columns `names`.
fn refused(operation: Operation, names: &[&str]) -> PlanShapeError {
    PlanNode::new(operation, schema(names), query_origin())
        .expect_err("a malformed node")
        .error
}

/// Whether the node of `operation` and the columns `names` is well formed.
fn accepted(operation: Operation, names: &[&str]) -> bool {
    PlanNode::new(operation, schema(names), query_origin()).is_ok()
}

fn filter(input: PlanNode) -> Operation {
    Operation::Filter {
        input: Box::new(input),
        predicate: true_literal(),
    }
}

fn join(left: PlanNode, right: PlanNode) -> Operation {
    Operation::Join {
        left: Box::new(left),
        right: Box::new(right),
        relationship: name("ORDERS_CUSTOMERS"),
        kind: JoinKind::Left,
        on: NonEmpty::one(JoinCondition {
            left: ColumnName::new("id"),
            right: ColumnName::new("C.id"),
        }),
        temporal: None,
        right_prefix: ColumnPrefix::new("C."),
    }
}

fn full_join(left: PlanNode, right: PlanNode) -> Operation {
    Operation::FullJoin {
        left: Box::new(left),
        right: Box::new(right),
        on: NonEmpty::one(JoinCondition {
            left: ColumnName::new("id"),
            right: ColumnName::new("S.id"),
        }),
        right_prefix: ColumnPrefix::new("S."),
    }
}

fn rank(input: PlanNode) -> Operation {
    Operation::Rank {
        input: Box::new(input),
        rankings: vec![RankColumn {
            name: ColumnName::new("position"),
            partition_by: Vec::new(),
            order_by: vec![SortItem {
                column: ColumnName::new("id"),
                direction: Direction::Asc,
                nulls: NullsOrder::Last,
            }],
            method: RankMethod::Rank,
        }],
    }
}

#[test]
fn e4_3_a_node_that_keeps_its_input_has_its_input_columns() {
    assert!(accepted(filter(scan("ORDERS", &["id"])), &["id"]));
    let input = scan("ORDERS", &["id"]);
    let shared = PlanNode::filter(input.clone(), true_literal(), query_origin());
    assert!(shared.schema().is_shared_with(input.schema()));
    assert_eq!(
        refused(filter(scan("ORDERS", &["id"])), &["other"]),
        PlanShapeError::InputColumnsChanged
    );
}

#[test]
fn e4_3_2_a_join_outputs_columns_of_its_left_then_its_right_input() {
    let (left, right) = (scan("ORDERS", &["id", "total"]), scan("C", &["C.id"]));
    assert!(accepted(
        join(left.clone(), right.clone()),
        &["total", "C.id"]
    ));
    assert_eq!(
        refused(join(left, right), &["C.id", "total"]),
        PlanShapeError::JoinColumnsOutOfInputs
    );
}

#[test]
fn chk_6_6_a_full_join_reads_its_right_columns_under_its_prefix() {
    let (left, right) = (scan("BASE", &["id"]), scan("SUMMARY", &["id"]));
    assert!(accepted(
        full_join(left.clone(), right.clone()),
        &["id", "S.id"]
    ));
    assert_eq!(
        refused(full_join(left, right), &["id", "id"]),
        PlanShapeError::JoinColumnsOutOfInputs
    );
}

#[test]
fn e4_3_a_project_outputs_its_expression_names() {
    let project = || Operation::Project {
        input: Box::new(scan("ORDERS", &["id"])),
        expressions: vec![NamedExpression {
            name: ColumnName::new("one"),
            expression: true_literal(),
            derived: None,
        }],
    };
    assert!(accepted(project(), &["one"]));
    assert_eq!(
        refused(project(), &["id"]),
        PlanShapeError::ItemNamesMismatch
    );
}

#[test]
fn e4_3_7_a_stitch_column_names_a_branch_of_its_node() {
    let stitch = |branch| Operation::Stitch {
        branches: vec![scan("ORDERS", &["region", "total"])],
        keys: vec![ColumnName::new("region")],
        columns: vec![StitchColumn {
            name: ColumnName::new("total"),
            branch,
            empty_value: None,
        }],
    };
    assert!(accepted(stitch(0), &["region", "total"]));
    assert_eq!(
        refused(stitch(1), &["region", "total"]),
        PlanShapeError::UnknownBranch
    );
}

#[test]
fn e4_3_18_a_concatenate_has_two_inputs_with_the_same_columns() {
    let concatenate = |inputs| Operation::Concatenate { inputs };
    let one = vec![scan("A", &["id"])];
    assert_eq!(
        refused(concatenate(one), &["id"]),
        PlanShapeError::TooFewInputs
    );
    let same = vec![scan("A", &["id"]), scan("B", &["id"])];
    assert!(accepted(concatenate(same), &["id"]));
    let different = vec![scan("A", &["id"]), scan("B", &["other"])];
    assert_eq!(
        refused(concatenate(different), &["id"]),
        PlanShapeError::InputNamesDiffer
    );
}

#[test]
fn e4_3_19_a_set_operation_has_inputs_with_the_same_columns() {
    let operation = |right: &str| Operation::SetOperation {
        kind: SetOperator::Union,
        all: false,
        left: Box::new(scan("A", &["id"])),
        right: Box::new(scan("B", &[right])),
    };
    assert!(accepted(operation("id"), &["id"]));
    assert_eq!(
        refused(operation("other"), &["id"]),
        PlanShapeError::InputNamesDiffer
    );
}

#[test]
fn e4_3_14_periods_outputs_one_column() {
    let periods = || Operation::Periods {
        from: DateValue::new(2026, 1, 1).expect("a date"),
        to: DateValue::new(2026, 1, 31).expect("a date"),
        grain: Grain::Month,
        shift: None,
    };
    assert!(accepted(periods(), &["period"]));
    assert_eq!(
        refused(periods(), &["period", "other"]),
        PlanShapeError::PeriodsWidth
    );
}

#[test]
fn e4_3_a_rank_outputs_its_input_columns_then_its_rankings() {
    assert!(accepted(rank(scan("ORDERS", &["id"])), &["id", "position"]));
    assert_eq!(
        refused(rank(scan("ORDERS", &["id"])), &["position", "id"]),
        PlanShapeError::ItemNamesMismatch
    );
}

#[test]
fn e4_3_a_rebuilt_node_derives_its_schema_from_its_new_inputs() {
    let ranked = PlanNode::new(
        rank(scan("ORDERS", &["id"])),
        schema(&["id", "position"]),
        query_origin(),
    )
    .expect("a valid plan node");
    let rebuilt = ranked
        .with_operation(rank(scan("ORDERS", &["id", "total"])))
        .expect("a valid rebuilt node");
    assert_eq!(rebuilt.schema(), &schema(&["id", "total", "position"]));

    let filtered = PlanNode::filter(scan("ORDERS", &["id"]), true_literal(), query_origin());
    let narrower = scan("ORDERS", &["total"]);
    let rebuilt = filtered
        .with_operation(filter(narrower.clone()))
        .expect("a valid rebuilt node");
    assert!(rebuilt.schema().is_shared_with(narrower.schema()));

    let project = PlanNode::new(
        Operation::Project {
            input: Box::new(scan("ORDERS", &["id"])),
            expressions: Vec::new(),
        },
        schema(&[]),
        query_origin(),
    )
    .expect("a valid plan node");
    let rebuilt = project
        .with_operation(Operation::Project {
            input: Box::new(narrower),
            expressions: Vec::new(),
        })
        .expect("a valid rebuilt node");
    assert_eq!(rebuilt.schema(), project.schema());
}

#[test]
fn e4_3_a_malformed_node_reads_as_its_error_and_keeps_its_origin() {
    let refused = PlanNode::new(filter(scan("ORDERS", &["id"])), schema(&[]), query_origin())
        .expect_err("a malformed node");
    assert_eq!(refused.origin, query_origin());
    assert_eq!(refused.to_string(), refused.error.to_string());
    let every = [
        PlanShapeError::InputColumnsChanged,
        PlanShapeError::JoinColumnsOutOfInputs,
        PlanShapeError::ItemNamesMismatch,
        PlanShapeError::UnknownBranch,
        PlanShapeError::TooFewInputs,
        PlanShapeError::InputNamesDiffer,
        PlanShapeError::PeriodsWidth,
    ];
    let texts: std::collections::BTreeSet<String> = every.iter().map(ToString::to_string).collect();
    assert_eq!(texts.len(), every.len());
    let error: &dyn std::error::Error = &refused;
    assert_eq!(
        error.to_string(),
        PlanShapeError::InputColumnsChanged.to_string()
    );
}

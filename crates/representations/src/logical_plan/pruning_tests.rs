//! Unit tests of the columns each node of a plan carries (E6-4.14).

use menura_contracts::types::common::LogicalType;
use menura_model::expression::{
    AggregateCall, DateUnit, Expression, Identifier, Literal, Reference, ScalarFunction,
    SimpleAggregate,
};
use menura_model::internal_model::ValidToBound;

use super::{
    CarriedColumns, JoinCondition, JoinKind, NamedExpression, Operation, OutputSchema, PlanNode,
    SchemaColumn, TemporalCoverage,
};
use crate::check_shapes::VersionRange;
use crate::names::{ColumnName, ColumnPrefix};
use crate::test_support::{in_model, name};

fn columns(names: &[&str]) -> OutputSchema {
    OutputSchema::new(
        names
            .iter()
            .map(|text| SchemaColumn {
                name: ColumnName::new(text),
                logical_type: LogicalType::Date,
                nullable: true,
            })
            .collect(),
    )
}

fn scan(dataset: &str, names: &[&str]) -> PlanNode {
    PlanNode::new(
        Operation::Scan {
            dataset: name(dataset),
            row_identity: None,
        },
        columns(names),
        in_model("/semantic_model/0/datasets/0"),
    )
}

fn column(text: &str) -> Expression {
    Expression::Reference(Reference {
        qualifier: None,
        name: Identifier::delimited(text).expect("a column name"),
    })
}

/// `Aggregate` by `key` over `input`, with no component.
fn grouped(input: PlanNode, key: &str) -> PlanNode {
    PlanNode::new(
        Operation::Aggregate {
            input: Box::new(input),
            keys: vec![NamedExpression {
                name: ColumnName::new(key),
                expression: column(key),
                derived: None,
            }],
            components: Vec::new(),
        },
        columns(&[key]),
        in_model("/semantic_model/0/datasets/0"),
    )
}

fn carried(carried: &CarriedColumns, node: &PlanNode, names: &[&str]) -> Vec<bool> {
    names
        .iter()
        .map(|text| carried.carries(node, &ColumnName::new(text)))
        .collect()
}

#[test]
fn e6_4_14_a_node_carries_the_columns_read_above_it() {
    let scan = scan("ORDERS", &["A", "B", "C", "D", "E"]);
    let predicate = Expression::DateDiff {
        unit: DateUnit::Day,
        start: Box::new(Expression::Aggregate {
            call: AggregateCall::Simple {
                function: SimpleAggregate::Sum,
                argument: Box::new(column("A")),
            },
            filter: Some(Box::new(column("D"))),
        }),
        end: Box::new(Expression::DateAdd {
            unit: DateUnit::Day,
            amount: Box::new(Expression::Function {
                function: ScalarFunction::Day,
                arguments: vec![column("B")],
            }),
            operand: Box::new(Expression::DateAdd {
                unit: DateUnit::Day,
                amount: Box::new(Expression::Literal(Literal::Null)),
                operand: Box::new(column("C")),
            }),
        }),
    };
    let schema = scan.schema().clone();
    let filter = PlanNode::new(
        Operation::Filter {
            input: Box::new(scan),
            predicate,
        },
        schema,
        in_model("/semantic_model/0/datasets/0"),
    );
    let plan = grouped(filter, "D");
    let carried_columns = CarriedColumns::of(&plan);
    let scan = plan.inputs()[0].inputs()[0];

    assert_eq!(
        carried(&carried_columns, scan, &["A", "B", "C", "D", "E"]),
        [true, true, true, true, false]
    );
}

/// The temporal `Join` of `ORDERS` and the versions of `STORES`, by `STORE_ID`, each order
/// matched with the version that covers its `ORDER_DATE`.
fn temporal_join() -> PlanNode {
    let left = scan("ORDERS", &["ORDER_DATE", "STORE_ID", "UNREAD"]);
    let right = scan("STORES", &["J1.STORE_ID", "J1.FROM", "J1.TO", "J1.UNREAD"]);
    let schema = columns(&[
        "ORDER_DATE",
        "STORE_ID",
        "UNREAD",
        "J1.STORE_ID",
        "J1.FROM",
        "J1.TO",
        "J1.UNREAD",
    ]);
    PlanNode::new(
        Operation::Join {
            left: Box::new(left),
            right: Box::new(right),
            relationship: name("ORDERS_TO_STORES"),
            kind: JoinKind::Left,
            on: vec![JoinCondition {
                left: ColumnName::new("STORE_ID"),
                right: ColumnName::new("J1.STORE_ID"),
            }],
            temporal: Some(TemporalCoverage {
                from_time: ColumnName::new("ORDER_DATE"),
                range: VersionRange {
                    valid_from: ColumnName::new("J1.FROM"),
                    valid_to: ColumnName::new("J1.TO"),
                    valid_to_bound: ValidToBound::Exclusive,
                    open_end: None,
                },
                compared_as: LogicalType::Date,
            }),
            right_prefix: ColumnPrefix::new("J1."),
        },
        schema,
        in_model("/semantic_model/0/relationships/0"),
    )
}

#[test]
fn e6_4_14_the_left_input_of_a_temporal_join_carries_every_column() {
    let plan = grouped(temporal_join(), "STORE_ID");
    let carried_columns = CarriedColumns::of(&plan);
    let join = plan.inputs()[0];
    let inputs = join.inputs();

    assert_eq!(
        carried(
            &carried_columns,
            inputs[0],
            &["ORDER_DATE", "STORE_ID", "UNREAD"]
        ),
        [true, true, true]
    );
    assert_eq!(
        carried(
            &carried_columns,
            inputs[1],
            &["J1.STORE_ID", "J1.FROM", "J1.TO", "J1.UNREAD"]
        ),
        [true, true, true, false]
    );
}

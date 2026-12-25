//! Unit tests of the columns each node of a plan carries (E6-4.14).

use crate::non_empty::NonEmpty;
use menura_contracts::types::common::LogicalType;
use menura_model::expression::{
    AggregateCall, DateUnit, Expression, Identifier, Literal, Reference, ScalarFunction,
    SimpleAggregate,
};
use std::num::NonZeroU64;

use menura_contracts::types::common::Grain;
use menura_model::expression::DateValue;
use menura_model::internal_model::{FieldPath, ValidToBound};

use super::{
    CarriedColumns, JoinCondition, JoinKind, NamedExpression, Operation, OutputSchema, PeriodShift,
    PlanNode, SchemaColumn, ShiftedRange, TemporalCoverage,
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
    .expect("a valid plan node")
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
    .expect("a valid plan node")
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
    )
    .expect("a valid plan node");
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
            on: NonEmpty::one(JoinCondition {
                left: ColumnName::new("STORE_ID"),
                right: ColumnName::new("J1.STORE_ID"),
            }),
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
    .expect("a valid plan node")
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

/// `Filter` of `input` by `predicate`, with the schema of `input`.
fn filtered(input: PlanNode, predicate: Expression) -> PlanNode {
    let schema = input.schema().clone();
    PlanNode::new(
        Operation::Filter {
            input: Box::new(input),
            predicate,
        },
        schema,
        in_model("/semantic_model/0/datasets/0"),
    )
    .expect("a valid plan node")
}

#[test]
fn e6_4_12_two_steps_carry_the_same_columns_only_when_the_same_columns_are_read_after_them() {
    let plan = grouped(filtered(scan("ORDERS", &["A", "D"]), column("A")), "D");
    let carried_columns = CarriedColumns::of(&plan);
    let filter = plan.inputs()[0];
    let scan = filter.inputs()[0];

    assert!(carried_columns.same(filter, filter));
    assert!(!carried_columns.same(filter, scan));
}

#[test]
fn e6_4_14_a_shifted_filter_reads_its_range_and_its_query_filters() {
    let scan = scan("ORDERS", &["A", "B", "C", "D"]);
    let schema = scan.schema().clone();
    let range = ShiftedRange {
        column: column("A"),
        field: FieldPath {
            dataset: name("ORDERS"),
            field: name("A"),
        },
        from: DateValue::new(2026, 1, 1).expect("a date"),
        to: DateValue::new(2026, 1, 31).expect("a date"),
        shift: PeriodShift {
            query_grain: Grain::Month,
            grain: Grain::Month,
            offset: NonZeroU64::MIN,
        },
    };
    let shifted = PlanNode::new(
        Operation::ShiftedFilter {
            input: Box::new(scan),
            predicate: Some(column("B")),
            range,
        },
        schema,
        in_model("/semantic_model/0/datasets/0"),
    )
    .expect("a valid plan node");
    let plan = grouped(shifted, "D");
    let carried_columns = CarriedColumns::of(&plan);
    let scan = plan.inputs()[0].inputs()[0];

    assert_eq!(
        carried(&carried_columns, scan, &["A", "B", "C", "D"]),
        [true, true, false, true]
    );
}

#[test]
fn e6_4_14_a_schema_is_shared_with_its_clones_only() {
    let schema = columns(&["A"]);

    assert!(schema.is_shared_with(&schema.clone()));
    assert!(!schema.is_shared_with(&columns(&["A"])));
}

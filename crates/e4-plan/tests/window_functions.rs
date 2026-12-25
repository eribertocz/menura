//! The `WindowFunctions` node of a block (E4-3.21, SQN-6.5, SQN-6.6), named after the rule IDs.

use menura_contracts::types::common::{FloatBits, IntegerBits, LogicalType};
use menura_contracts::types::query::{Direction, NullsOrder};
use menura_e4_plan::nested::{WindowArgument, WindowRequest, window_functions};
use menura_model::expression::{DecimalLiteral, Expression, IntegerLiteral, Literal};
use menura_model::internal_model::NormalizedName;
use menura_representations::logical_plan::{
    Operation, OutputSchema, PlanNode, SchemaColumn, WindowFrame, WindowFunction,
};
use menura_representations::names::ColumnName;
use menura_representations::origin::{Origin, QueryLocation};

// `cfg(test)` marks the helpers as test code, where `unwrap` is allowed (clippy.toml).
#[cfg(test)]
mod fixture {
    use super::*;

    pub(super) fn column(name: &str, logical_type: LogicalType, nullable: bool) -> SchemaColumn {
        SchemaColumn {
            name: ColumnName::new(name),
            logical_type,
            nullable,
        }
    }

    pub(super) fn location() -> QueryLocation {
        QueryLocation::new("/sql", None)
    }

    /// A `Scan` with an integer `id`, a `decimal(7,2)` `amount` and a text `region`.
    pub(super) fn input() -> PlanNode {
        PlanNode::new(
            Operation::Scan {
                dataset: NormalizedName::new("SALES"),
                row_identity: None,
            },
            OutputSchema::new(vec![
                column(
                    "id",
                    LogicalType::Integer {
                        bits: IntegerBits::ThirtyTwo,
                        signed: true,
                    },
                    false,
                ),
                column(
                    "amount",
                    LogicalType::Decimal {
                        precision: 7,
                        scale: 2,
                    },
                    false,
                ),
                column("region", LogicalType::Text, true),
            ]),
            Origin::Query(location()),
        )
        .expect("a valid plan node")
    }

    pub(super) fn request(
        function: WindowFunction,
        arguments: Vec<WindowArgument>,
    ) -> WindowRequest {
        WindowRequest {
            name: ColumnName::new("w"),
            function,
            arguments,
            partition: vec![2],
            order: vec![(0, Direction::Asc, NullsOrder::Last)],
            frame: None,
            origin: location(),
        }
    }

    pub(super) fn added_column(
        function: WindowFunction,
        arguments: Vec<WindowArgument>,
    ) -> SchemaColumn {
        let plan = window_functions(input(), &[request(function, arguments)]).unwrap();
        plan.schema().columns().last().unwrap().clone()
    }

    pub(super) fn big_integer() -> LogicalType {
        LogicalType::Integer {
            bits: IntegerBits::SixtyFour,
            signed: true,
        }
    }
}

use fixture::{added_column, big_integer, input, request};

#[test]
fn e4_3_21_the_node_appends_one_column_per_function_after_its_input() {
    let requests = [
        request(WindowFunction::RowNumber, Vec::new()),
        WindowRequest {
            name: ColumnName::new("running"),
            frame: Some(WindowFrame::RowsToCurrent),
            ..request(WindowFunction::Sum, vec![WindowArgument::Column(1)])
        },
    ];
    let plan = window_functions(input(), &requests).unwrap();
    let names: Vec<&str> = plan
        .schema()
        .columns()
        .iter()
        .map(|column| column.name.as_str())
        .collect();
    assert_eq!(names, ["id", "amount", "region", "w", "running"]);
    let Operation::WindowFunctions {
        input: read,
        functions,
    } = plan.operation()
    else {
        panic!("expected a WindowFunctions node");
    };
    assert_eq!(read.schema().columns().len(), 3);
    assert_eq!(functions.len(), 2);
    assert_eq!(functions[1].partition, [ColumnName::new("region")]);
    assert_eq!(functions[1].frame, Some(WindowFrame::RowsToCurrent));
    let unchanged = window_functions(input(), &[]).unwrap();
    assert!(matches!(unchanged.operation(), Operation::Scan { .. }));
}

#[test]
fn sqn_6_5_ranking_and_count_functions_return_a_signed_64_bit_integer() {
    for function in [
        WindowFunction::RowNumber,
        WindowFunction::Rank,
        WindowFunction::DenseRank,
        WindowFunction::Ntile(3),
        WindowFunction::CountRows,
    ] {
        let added = added_column(function, Vec::new());
        assert_eq!(added.logical_type, big_integer(), "{function:?}");
        assert!(!added.nullable, "{function:?}");
    }
    let count = added_column(WindowFunction::Count, vec![WindowArgument::Column(2)]);
    assert_eq!(count.logical_type, big_integer());
}

#[test]
fn sqn_6_5_percent_rank_and_cume_dist_return_a_64_bit_float() {
    for function in [WindowFunction::PercentRank, WindowFunction::CumeDist] {
        let added = added_column(function, Vec::new());
        assert_eq!(
            added.logical_type,
            LogicalType::Float {
                bits: FloatBits::SixtyFour
            }
        );
    }
}

#[test]
fn sqn_6_5_offset_and_value_functions_return_the_nullable_type_of_their_value() {
    let decimal = LogicalType::Decimal {
        precision: 7,
        scale: 2,
    };
    for function in [
        WindowFunction::Lag(1),
        WindowFunction::Lead(2),
        WindowFunction::FirstValue,
        WindowFunction::LastValue,
        WindowFunction::NthValue(2),
    ] {
        let added = added_column(function, vec![WindowArgument::Column(1)]);
        assert_eq!(added.logical_type, decimal, "{function:?}");
        assert!(added.nullable, "{function:?}");
    }
    let default = Expression::Literal(Literal::Decimal(DecimalLiteral::new("1", "50").unwrap()));
    let with_default = added_column(
        WindowFunction::Lag(1),
        vec![WindowArgument::Column(1), WindowArgument::Constant(default)],
    );
    assert_eq!(with_default.logical_type, decimal);
}

#[test]
fn sqn_6_5_window_aggregates_return_the_type_of_the_same_aggregate() {
    let sum = added_column(WindowFunction::Sum, vec![WindowArgument::Column(1)]);
    assert_eq!(
        sum.logical_type,
        LogicalType::Decimal {
            precision: 38,
            scale: 2
        }
    );
    assert!(sum.nullable);
    let minimum = added_column(WindowFunction::Min, vec![WindowArgument::Column(2)]);
    assert_eq!(minimum.logical_type, LogicalType::Text);
    let average = added_column(WindowFunction::Avg, vec![WindowArgument::Column(0)]);
    assert!(matches!(average.logical_type, LogicalType::Float { .. }));
    let maximum = added_column(WindowFunction::Max, vec![WindowArgument::Column(0)]);
    assert!(matches!(maximum.logical_type, LogicalType::Integer { .. }));
}

#[test]
fn e4_3_21_a_function_over_a_column_the_input_lacks_is_an_internal_error() {
    let missing = request(WindowFunction::Sum, vec![WindowArgument::Column(9)]);
    assert!(window_functions(input(), &[missing]).is_err());
    let unknown_order = WindowRequest {
        order: vec![(9, Direction::Asc, NullsOrder::Last)],
        ..request(WindowFunction::RowNumber, Vec::new())
    };
    assert!(window_functions(input(), &[unknown_order]).is_err());
    let text_sum = request(WindowFunction::Sum, vec![WindowArgument::Column(2)]);
    assert!(window_functions(input(), &[text_sum]).is_err());
    let integer = Expression::Literal(Literal::Integer(IntegerLiteral::new("1").unwrap()));
    let mismatched = request(
        WindowFunction::Lag(1),
        vec![WindowArgument::Column(2), WindowArgument::Constant(integer)],
    );
    assert!(window_functions(input(), &[mismatched]).is_err());
}

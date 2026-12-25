//! Tests of the columns of a generated `Stitch` (issue #317): the result schema keeps the
//! nullability of the `Stitch` (PLN-1), the presence column never collides with a branch column
//! (E6-4.12), a `Stitch` whose columns do not match its branches is an internal error, and one
//! whose schema is not its keys then its columns cannot be built (E4-3).

// `cfg(test)` marks the helpers as test code, where `expect` and `panic!` are allowed
// (clippy.toml).
#[cfg(test)]
mod support;

use menura_contracts::types::common::LogicalType;
use menura_generator_duckdb::InvariantViolation;
use menura_representations::logical_plan::{Operation, OutputSchema, PlanNode, PlanShapeError};
use support::{
    TWO_METRICS, aggregate, big_integer, column, component, decimal, from_model, generate,
    generated, huge_integer, named, query, region_amount, region_count, scan, stitch,
    two_branch_columns, two_branches,
};

#[test]
fn pln_1_stitched_columns_keep_the_nullability_of_the_stitch() {
    let generated = generated(&two_branches(), &TWO_METRICS);
    let nullable: Vec<(&str, bool)> = generated
        .result_schema
        .iter()
        .map(|column| (column.name.as_str(), column.nullable))
        .collect();
    assert_eq!(
        nullable,
        vec![
            ("REGION", true),
            ("ORDER_COUNT", false),
            ("TOTAL_QUANTITY", true),
            ("TOTAL_AMOUNT", true),
        ]
    );
}

#[test]
fn e6_4_12_presence_column_never_collides_with_a_branch_column() {
    let present = aggregate(
        scan("ORDERS", &["QUANTITY", "REGION"]),
        vec![named("REGION", "REGION")],
        vec![component("menura.present", "SUM(QUANTITY)", None)],
        vec![
            column("REGION", LogicalType::Text, true),
            column("menura.present", huge_integer(), true),
        ],
    );
    let plan = stitch(
        vec![present, region_amount()],
        &["REGION"],
        vec![
            column("REGION", LogicalType::Text, true),
            column("menura.present", huge_integer(), true),
            column("TOTAL_AMOUNT", decimal(38, 2), true),
        ],
        &[0, 1],
        &[],
    );
    let sql = generated(&plan, &["menura.present", "TOTAL_AMOUNT"]).sql;
    assert!(sql.contains(r#"TRUE AS "menura.present.""#), "{sql}");
}

#[test]
fn e4_3_7_stitch_key_missing_in_a_branch_is_an_error() {
    let mut columns = two_branch_columns();
    columns[0] = column("CREATED_MONTH", LogicalType::Text, true);
    let plan = stitch(
        vec![region_count(), region_amount()],
        &["CREATED_MONTH"],
        columns,
        &[0, 0, 1],
        &["ORDER_COUNT"],
    );
    let error = generate(&plan, &query(&["REGION"], &TWO_METRICS)).expect_err("unknown key");
    assert_eq!(error.violation(), Some(InvariantViolation::UnknownColumn));
}

#[test]
fn e4_3_7_stitch_column_of_no_branch_is_an_error() {
    let mut columns = two_branch_columns();
    columns.push(column("MISSING", big_integer(), true));
    let plan = stitch(
        vec![region_count(), region_amount()],
        &["REGION"],
        columns,
        &[0, 0, 1, 1],
        &["ORDER_COUNT"],
    );
    let error = generate(
        &plan,
        &query(
            &["REGION"],
            &["ORDER_COUNT", "TOTAL_QUANTITY", "TOTAL_AMOUNT", "MISSING"],
        ),
    )
    .expect_err("unknown column");
    assert_eq!(error.violation(), Some(InvariantViolation::UnknownColumn));
}

#[test]
fn e4_3_7_stitch_column_of_an_unknown_branch_cannot_be_built() {
    let Operation::Stitch {
        branches,
        keys,
        mut columns,
    } = two_branches().operation().clone()
    else {
        panic!("a stitch");
    };
    if let Some(last) = columns.last_mut() {
        last.branch = 2;
    }
    let refused = PlanNode::new(
        Operation::Stitch {
            branches,
            keys,
            columns,
        },
        two_branches().schema().clone(),
        from_model("/semantic_model/0/metrics/0"),
    )
    .expect_err("an unknown branch");
    assert_eq!(refused.error, PlanShapeError::UnknownBranch);
}

#[test]
fn e4_3_7_stitch_schema_out_of_column_order_cannot_be_built() {
    let mut columns = two_branch_columns();
    columns.swap(1, 3);
    let refused = PlanNode::new(
        two_branches().operation().clone(),
        OutputSchema::new(columns),
        from_model("/semantic_model/0/metrics/0"),
    )
    .expect_err("schema out of order");
    assert_eq!(refused.error, PlanShapeError::ItemNamesMismatch);
}

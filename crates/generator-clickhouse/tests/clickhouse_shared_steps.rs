//! Tests of the steps of `ClickHouse` that serve several readers: a step carries only the
//! columns read after it (E6-4.14), and only equal subplans of a SQL-form join share a step
//! (E6-4.12).

// `cfg(test)` marks the helpers as test code, where `expect` and `panic!` are allowed
// (clippy.toml).
#[cfg(test)]
mod support;

use menura_contracts::types::common::LogicalType;
use menura_representations::logical_plan::{Operation, OutputSchema, PlanNode};
use menura_representations::names::ColumnPrefix;
use menura_representations::query_tree::RelationJoinKind;
use support::{
    aggregate, big_integer, column, component, filter, from_query, generate, huge_integer,
    joined_scan, named, parse, query, region_count, region_quantities, scan, stitch,
};

#[test]
fn e6_4_14_a_query_filter_carries_only_the_columns_read_after_it() {
    let plan = aggregate(
        filter(
            scan("ORDERS", &["IS_PAID", "QUANTITY", "REGION"]),
            "IS_PAID",
            from_query("/query/filters/0"),
        ),
        vec![named("REGION", "REGION")],
        vec![component("ORDER_COUNT", "COUNT(*)", None)],
        vec![
            column("REGION", LogicalType::Text, true),
            column("ORDER_COUNT", big_integer(), false),
        ],
    );

    let sql = generate(&plan, &query(&["REGION"], &["ORDER_COUNT"]))
        .expect("SQL")
        .sql;
    assert!(
        sql.contains(
            "\"menura_2_filter\" AS (\n    SELECT\n      \"REGION\"\n    FROM \"menura_1_scan\"\n    WHERE \"IS_PAID\""
        ),
        "{sql}"
    );
}

#[test]
fn e6_4_12_equal_nodes_outside_a_sql_form_join_are_each_written() {
    let plan = stitch(
        vec![region_count(), region_quantities()],
        &["REGION"],
        vec![
            column("REGION", LogicalType::Text, true),
            column("ORDER_COUNT", big_integer(), false),
            column("TOTAL_QUANTITY", huge_integer(), true),
            column("DISTINCT_QUANTITIES", big_integer(), false),
        ],
        &[0, 0, 1],
        &["ORDER_COUNT", "DISTINCT_QUANTITIES"],
    );

    let sql = generate(
        &plan,
        &query(
            &["REGION"],
            &["ORDER_COUNT", "TOTAL_QUANTITY", "DISTINCT_QUANTITIES"],
        ),
    )
    .expect("SQL")
    .sql;
    assert_eq!(sql.matches("FROM \"main\".\"orders\"").count(), 2, "{sql}");
}

/// An inner `RelationJoin` of `ORDERS` with itself on `QUANTITY`, the right side under `J1.`.
#[cfg(test)]
fn self_join() -> PlanNode {
    let left = scan("ORDERS", &["QUANTITY", "REGION"]);
    let right = joined_scan("ORDERS", "J1.", &["QUANTITY", "REGION"]);
    let columns = left
        .schema()
        .columns()
        .iter()
        .chain(right.schema().columns())
        .cloned()
        .collect();
    PlanNode::new(
        Operation::RelationJoin {
            left: Box::new(left),
            right: Box::new(right),
            relation: 2,
            kind: RelationJoinKind::Inner,
            condition: Some(parse(r#"QUANTITY = "J1.QUANTITY""#)),
            relationships: Vec::new(),
            right_prefix: ColumnPrefix::new("J1."),
        },
        OutputSchema::new(columns),
        from_query("/query/from/1"),
    )
    .expect("a valid plan node")
}

/// The `Aggregate` by `REGION` of `input` with the one component `name`, `call`.
fn by_region(input: PlanNode, name: &str, call: &str) -> PlanNode {
    aggregate(
        input,
        vec![named("REGION", "REGION")],
        vec![component(name, call, None)],
        vec![
            column("REGION", LogicalType::Text, true),
            column(name, big_integer(), false),
        ],
    )
}

#[test]
fn e6_4_12_equal_subplans_of_a_sql_form_join_share_one_step() {
    let plan = stitch(
        vec![
            by_region(self_join(), "ORDER_COUNT", "COUNT(*)"),
            by_region(
                self_join(),
                "DISTINCT_QUANTITIES",
                "COUNT(DISTINCT QUANTITY)",
            ),
        ],
        &["REGION"],
        vec![
            column("REGION", LogicalType::Text, true),
            column("ORDER_COUNT", big_integer(), false),
            column("DISTINCT_QUANTITIES", big_integer(), false),
        ],
        &[0, 1],
        &["ORDER_COUNT", "DISTINCT_QUANTITIES"],
    );

    let sql = generate(
        &plan,
        &query(&["REGION"], &["ORDER_COUNT", "DISTINCT_QUANTITIES"]),
    )
    .expect("SQL")
    .sql;
    assert_eq!(sql.matches("_join\" AS (").count(), 1, "{sql}");
    assert_eq!(sql.matches("FROM \"menura_3_join\"").count(), 2, "{sql}");
}

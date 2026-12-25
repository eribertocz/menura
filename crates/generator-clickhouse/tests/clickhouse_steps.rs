//! Tests of the steps that order and rank the result rows in `ClickHouse`: a `Rank` step
//! writes its window function (RNK-7.1) and a `Limit` step its `LIMIT` (E6-4.8).

// `cfg(test)` marks the helpers as test code, where `expect` and `panic!` are allowed
// (clippy.toml).
#[cfg(test)]
mod support;

use menura_contracts::types::common::{IntegerBits, LogicalType};
use menura_contracts::types::query::{Direction, NullsOrder, RankMethod};
use menura_representations::bound_query::{
    BoundOrderItem, BoundQuery, BoundQueryParts, BoundRanking,
};
use menura_representations::logical_plan::{
    Operation, OutputSchema, PlanNode, RankColumn, SortItem,
};
use menura_representations::names::{ColumnName, OutputName};
use support::{at, column, from_query, generate, limit, query, region_count, sort};

/// The query of [`region_count`] with the ranking of [`ranked`].
fn ranked_query() -> BoundQuery {
    let plain = query(&["REGION"], &["ORDER_COUNT", "TOTAL_QUANTITY"]);
    let rankings = vec![BoundRanking {
        output_name: OutputName::new("ORDER_RANK"),
        partition_by: Vec::new(),
        order: vec![BoundOrderItem {
            column: 1,
            direction: Direction::Desc,
            nulls: NullsOrder::Last,
            origin: at("/query/rankings/0/order/0"),
        }],
        method: RankMethod::DenseRank,
        keep: None,
        origin: at("/query/rankings/0"),
    }];
    let parts = BoundQueryParts {
        rankings,
        ..BoundQueryParts::default()
    };
    BoundQuery::new(plain.columns().clone(), plain.time().clone(), parts)
}

/// `Rank` of `input` by `ORDER_COUNT`, descending, with `method`, adding `ORDER_RANK`.
#[cfg(test)]
fn ranked(input: PlanNode, method: RankMethod) -> PlanNode {
    let mut columns = input.schema().columns().to_vec();
    columns.push(column(
        "ORDER_RANK",
        LogicalType::Integer {
            bits: IntegerBits::SixtyFour,
            signed: false,
        },
        false,
    ));
    PlanNode::new(
        Operation::Rank {
            input: Box::new(input),
            rankings: vec![RankColumn {
                name: ColumnName::new("ORDER_RANK"),
                partition_by: Vec::new(),
                order_by: vec![SortItem {
                    column: ColumnName::new("ORDER_COUNT"),
                    direction: Direction::Desc,
                    nulls: NullsOrder::Last,
                }],
                method,
            }],
        },
        OutputSchema::new(columns),
        from_query("/query/rankings/0"),
    )
    .expect("a valid plan node")
}

#[test]
fn rnk_7_1_a_rank_step_writes_its_window_function() {
    let plan = ranked(region_count(), RankMethod::DenseRank);

    let sql = generate(&plan, &ranked_query()).expect("SQL").sql;
    assert!(sql.contains("dense_rank() OVER ("), "{sql}");
    assert!(sql.contains("AS \"ORDER_RANK\""), "{sql}");
}

#[test]
fn e6_4_8_a_limit_step_writes_its_limit() {
    let plan = limit(sort(region_count(), &[("REGION", false, false)]), 2);

    let sql = generate(
        &plan,
        &query(&["REGION"], &["ORDER_COUNT", "TOTAL_QUANTITY"]),
    )
    .expect("SQL")
    .sql;
    assert!(sql.contains("LIMIT 2"), "{sql}");
}

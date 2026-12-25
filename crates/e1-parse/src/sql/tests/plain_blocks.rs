//! Blocks without `AGG(…)` (SQN-4.1, SQN-4.9, SQN-5.4): ordinary aggregates, hidden
//! `ORDER BY` values and `SELECT DISTINCT`.

use menura_representations::columns::OutputColumn;
use menura_representations::query_tree::{
    QueryDimension, QueryDimensionKind, QueryMetricKind, ReferencePart,
};

use super::{assert_eqry_05, error, tree};

/// The hidden `ORDER BY` value columns of the block `sql`.
fn hidden_dimensions(sql: &str) -> Vec<QueryDimension> {
    tree(sql)
        .nesting()
        .map(|nesting| nesting.hidden_dimensions.clone())
        .unwrap_or_default()
}

#[test]
fn sqn_4_1_an_ordinary_aggregate_in_where_or_inside_another_aggregate_is_eqry_05() {
    for (sql, construct) in [
        (
            "SELECT region FROM slice.sales WHERE SUM(amount) > 1",
            "an aggregate function in WHERE",
        ),
        (
            "SELECT region, SUM(MAX(amount)) AS s FROM slice.sales GROUP BY region",
            "an aggregate function inside an ordinary aggregate",
        ),
        (
            "SELECT region, AGG(m) AS m FROM slice.sales GROUP BY region \
             HAVING SUM(MAX(amount)) > 1",
            "an aggregate function inside an ordinary aggregate",
        ),
        (
            "SELECT region, SUM((SELECT AGG(m) AS m FROM slice.sales)) AS s FROM slice.sales \
             GROUP BY region",
            "a subquery in the argument of an aggregate function",
        ),
    ] {
        assert_eqry_05(sql);
        assert!(error(sql).message.contains(construct), "{sql}");
    }
}

#[test]
fn sqn_4_1_an_expression_over_an_ordinary_aggregate_is_an_inline_metric() {
    let tree = tree("SELECT region, SUM(amount) + 1 AS s FROM slice.sales GROUP BY region");
    let kinds: Vec<bool> = tree
        .columns()
        .iter()
        .map(|column| {
            matches!(
                column,
                OutputColumn::Metric(metric) if matches!(metric.kind, QueryMetricKind::Inline(_))
            )
        })
        .collect();
    assert_eq!(kinds, [false, true]);
}

#[test]
fn sqn_4_9_an_order_by_value_that_no_item_returns_is_a_hidden_column() {
    let hidden = hidden_dimensions("SELECT region FROM slice.sales ORDER BY UPPER(channel)");
    assert!(
        matches!(hidden.as_slice(), [dimension] if matches!(dimension.kind, QueryDimensionKind::Expression(_))),
        "{hidden:?}"
    );
    let hidden = hidden_dimensions("SELECT region FROM slice.sales ORDER BY \"channel\"");
    let Some(QueryDimensionKind::Field { reference }) =
        hidden.first().map(|dimension| &dimension.kind)
    else {
        panic!("a hidden field: {hidden:?}");
    };
    assert_eq!(
        reference.parts(),
        [ReferencePart::Delimited("channel".to_owned())]
    );
}

#[test]
fn sqn_4_9_a_hidden_order_by_value_over_a_join_is_qualified() {
    let sql = "SELECT s.region FROM slice.sales AS s JOIN slice.targets AS t \
               ON s.region = t.region ORDER BY amount";
    assert!(
        error(sql)
            .message
            .contains("unqualified reference `amount`"),
        "{sql}"
    );
}

#[test]
fn sqn_5_4_an_order_by_item_that_select_distinct_does_not_return_is_eqry_05() {
    let sql = "SELECT DISTINCT region FROM slice.sales ORDER BY channel";
    assert_eqry_05(sql);
    assert!(
        error(sql)
            .message
            .contains("SELECT DISTINCT does not return"),
        "{sql}"
    );
}

#[test]
fn sqn_4_2_a_literal_item_that_group_by_does_not_list_is_a_constant_column() {
    for sql in [
        "SELECT 'all' AS label, AGG(m) AS m FROM slice.sales",
        "SELECT 'all' AS label, region, AGG(m) AS m FROM slice.sales GROUP BY region",
        "SELECT 1 + 2 AS three, SUM(amount) AS s FROM slice.sales",
    ] {
        let parsed = tree(sql);
        let first = parsed.columns().iter().next();
        assert!(
            matches!(first, Some(OutputColumn::Metric(metric))
                if matches!(metric.kind, QueryMetricKind::Inline(_))),
            "`{sql}` reads {first:?}"
        );
    }
}

#[test]
fn sqn_4_2_a_literal_item_that_group_by_lists_or_of_an_unaggregated_block_is_a_dimension() {
    for sql in [
        "SELECT 'all' AS label, AGG(m) AS m FROM slice.sales GROUP BY ALL",
        "SELECT 'all' AS label, AGG(m) AS m FROM slice.sales GROUP BY 1",
        "SELECT 'all' AS label, AGG(m) AS m FROM slice.sales GROUP BY 'all'",
        "SELECT 'all' AS label, region FROM slice.sales",
    ] {
        let parsed = tree(sql);
        let first = parsed.columns().iter().next();
        assert!(
            matches!(first, Some(OutputColumn::Dimension(dimension))
                if matches!(dimension.kind, QueryDimensionKind::Expression(_))),
            "`{sql}` reads {first:?}"
        );
    }
}

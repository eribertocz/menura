//! Window functions (SQN-6.1 to SQN-6.4): the calls, frames and orders a `SELECT` item may
//! hold, and the forms that are `EQRY-05`.

use menura_contracts::types::query::{Direction, NullsOrder};
use menura_representations::logical_plan::{WindowFrame, WindowFunction};
use menura_representations::query_tree::{QueryTree, QueryWindow};

use super::{assert_eqry_05, error, tree};

/// The window functions of the block `tree`, in text order.
fn windows(tree: &QueryTree) -> &[QueryWindow] {
    tree.nesting()
        .map_or(&[], |nesting| nesting.windows.as_slice())
}

/// The one window function of `item`, a `SELECT` item over `slice.sales`.
fn window_of(item: &str) -> QueryWindow {
    let tree = tree(&format!("SELECT region, {item} AS w FROM slice.sales"));
    match windows(&tree) {
        [window] => window.clone(),
        other => panic!("`{item}` should hold one window function, got {other:?}"),
    }
}

/// Each window function SQN-6.1 lists, written in a `SELECT` item, with its number of
/// arguments once read.
const LISTED: [(&str, WindowFunction, usize); 18] = [
    (
        "ROW_NUMBER() OVER (ORDER BY region)",
        WindowFunction::RowNumber,
        0,
    ),
    ("RANK() OVER (ORDER BY region)", WindowFunction::Rank, 0),
    (
        "DENSE_RANK() OVER (ORDER BY region)",
        WindowFunction::DenseRank,
        0,
    ),
    (
        "NTILE(4) OVER (ORDER BY region)",
        WindowFunction::Ntile(4),
        0,
    ),
    (
        "PERCENT_RANK() OVER (ORDER BY region)",
        WindowFunction::PercentRank,
        0,
    ),
    (
        "CUME_DIST() OVER (ORDER BY region)",
        WindowFunction::CumeDist,
        0,
    ),
    (
        "LAG(amount) OVER (ORDER BY region)",
        WindowFunction::Lag(1),
        1,
    ),
    (
        "LAG(amount, 2, 0) OVER (ORDER BY region)",
        WindowFunction::Lag(2),
        2,
    ),
    (
        "LEAD(amount, 3) OVER (ORDER BY region)",
        WindowFunction::Lead(3),
        1,
    ),
    (
        "FIRST_VALUE(amount) OVER (ORDER BY region)",
        WindowFunction::FirstValue,
        1,
    ),
    (
        "LAST_VALUE(amount) OVER (ORDER BY region)",
        WindowFunction::LastValue,
        1,
    ),
    (
        "NTH_VALUE(amount, 2) OVER (ORDER BY region)",
        WindowFunction::NthValue(2),
        1,
    ),
    ("SUM(amount) OVER ()", WindowFunction::Sum, 1),
    ("COUNT(amount) OVER ()", WindowFunction::Count, 1),
    ("COUNT(*) OVER ()", WindowFunction::CountRows, 0),
    ("AVG(amount) OVER ()", WindowFunction::Avg, 1),
    ("MIN(amount) OVER ()", WindowFunction::Min, 1),
    ("MAX(amount) OVER ()", WindowFunction::Max, 1),
];

#[test]
fn sqn_6_1_each_listed_window_function_is_read() {
    for (item, function, arguments) in LISTED {
        let window = window_of(item);
        assert_eq!(window.function, function, "{item}");
        assert_eq!(window.arguments.len(), arguments, "{item}");
    }
}

#[test]
fn sqn_6_1_a_window_aggregate_alone_does_not_aggregate_the_block() {
    let tree = tree("SELECT region, SUM(amount) OVER (PARTITION BY region) AS s FROM slice.sales");
    assert!(tree.nesting().is_some_and(|nesting| nesting.unaggregated));
    assert_eq!(windows(&tree)[0].partition.len(), 1);
}

#[test]
fn sqn_6_1_other_window_forms_are_eqry_05() {
    for item in [
        "STDDEV(amount) OVER ()",
        "SUM(DISTINCT amount) OVER ()",
        "COUNT(*) FILTER (WHERE amount > 1) OVER ()",
        "NTILE(0) OVER (ORDER BY region)",
        "NTILE(amount) OVER (ORDER BY region)",
        "NTILE(2147483648) OVER (ORDER BY region)",
        "LAG(amount, 1, 0, 2) OVER (ORDER BY region)",
        "RANK(amount) OVER (ORDER BY region)",
        "SUM(SUM(amount) OVER ()) OVER ()",
        "SUM(amount OVER ()) OVER ()",
        "SUM((SELECT AGG(m) FROM slice.sales)) OVER ()",
        "SUM(AGG(m)) OVER ()",
    ] {
        assert_eqry_05(&format!("SELECT region, {item} AS w FROM slice.sales"));
    }
}

#[test]
fn sqn_6_1_a_window_function_outside_a_select_item_is_eqry_05() {
    for sql in [
        "SELECT region FROM slice.sales ORDER BY ROW_NUMBER() OVER (ORDER BY region)",
        "SELECT region, AGG(m) AS m FROM slice.sales GROUP BY region \
         HAVING RANK() OVER (ORDER BY AGG(m)) > 1",
        "SELECT region, AGG(m) AS m FROM slice.sales GROUP BY region, ROW_NUMBER() OVER ()",
    ] {
        assert_eqry_05(sql);
    }
}

#[test]
fn sqn_6_2_an_aggregated_block_window_reads_group_by_entries_and_agg() {
    let tree = tree(
        "SELECT region, AGG(m) AS m, SUM(AGG(m)) OVER (ORDER BY region) AS running \
         FROM slice.sales GROUP BY region",
    );
    assert_eq!(windows(&tree).len(), 1);
    let error = error(
        "SELECT region, AGG(m) AS m, RANK() OVER (ORDER BY amount) AS r \
         FROM slice.sales GROUP BY region",
    );
    assert!(error.message.contains("`amount`"), "{error}");
}

#[test]
fn sqn_6_3_each_listed_frame_is_read() {
    for (frame, expected) in [
        ("", None),
        (
            " ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW",
            Some(WindowFrame::RowsToCurrent),
        ),
        (
            " ROWS BETWEEN 2 PRECEDING AND CURRENT ROW",
            Some(WindowFrame::RowsPrecedingToCurrent(2)),
        ),
        (
            " ROWS BETWEEN 1 PRECEDING AND 3 FOLLOWING",
            Some(WindowFrame::RowsPrecedingToFollowing(1, 3)),
        ),
        (
            " RANGE BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW",
            Some(WindowFrame::RangeToCurrent),
        ),
    ] {
        let window = window_of(&format!("SUM(amount) OVER (ORDER BY region{frame})"));
        assert_eq!(window.frame, expected, "{frame}");
    }
}

#[test]
fn sqn_6_3_an_unlisted_frame_or_a_frame_on_a_ranking_or_offset_function_is_eqry_05() {
    for item in [
        "SUM(amount) OVER (ORDER BY region ROWS BETWEEN 1 FOLLOWING AND 2 FOLLOWING)",
        "SUM(amount) OVER (ORDER BY region ROWS UNBOUNDED PRECEDING)",
        "SUM(amount) OVER (ORDER BY region RANGE BETWEEN 1 PRECEDING AND CURRENT ROW)",
        "SUM(amount) OVER (ORDER BY region GROUPS BETWEEN 1 PRECEDING AND CURRENT ROW)",
        "SUM(amount) OVER (ORDER BY region ROWS BETWEEN 0 PRECEDING AND CURRENT ROW)",
        "RANK() OVER (ORDER BY region ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW)",
        "LAG(amount) OVER (ORDER BY region ROWS BETWEEN 1 PRECEDING AND CURRENT ROW)",
    ] {
        assert_eqry_05(&format!("SELECT region, {item} AS w FROM slice.sales"));
    }
}

#[test]
fn sqn_6_4_a_window_order_without_nulls_sorts_null_as_the_largest_value() {
    let window = window_of(
        "RANK() OVER (ORDER BY amount, region DESC, channel NULLS FIRST, team_id DESC NULLS LAST)",
    );
    let placements: Vec<(Direction, NullsOrder)> = window
        .order
        .iter()
        .map(|order| (order.direction, order.nulls))
        .collect();
    assert_eq!(
        placements,
        [
            (Direction::Asc, NullsOrder::Last),
            (Direction::Desc, NullsOrder::First),
            (Direction::Asc, NullsOrder::First),
            (Direction::Desc, NullsOrder::Last),
        ]
    );
}

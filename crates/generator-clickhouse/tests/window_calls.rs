//! The window function calls of the dialect (SQN-6.1) and the frame it gives each (SQN-6.3).

use menura_generator::DialectStatements;
use menura_generator_clickhouse::ClickHouse;
use menura_representations::logical_plan::WindowFunction;

fn call(function: WindowFunction, arguments: &[&str], count: Option<&str>) -> String {
    let arguments: Vec<String> = arguments
        .iter()
        .map(|argument| (*argument).to_owned())
        .collect();
    ClickHouse.window_call(function, &arguments, count)
}

#[test]
fn sqn_6_1_each_window_function_has_its_clickhouse_call() {
    for (function, arguments, count, expected) in [
        (WindowFunction::RowNumber, &[][..], None, "row_number()"),
        (WindowFunction::Rank, &[], None, "rank()"),
        (WindowFunction::DenseRank, &[], None, "dense_rank()"),
        (
            WindowFunction::Ntile(3),
            &[],
            Some("{p1:Int32}"),
            "ntile({p1:Int32})",
        ),
        (WindowFunction::PercentRank, &[], None, "percent_rank()"),
        (WindowFunction::CumeDist, &[], None, "cume_dist()"),
        (
            WindowFunction::Lag(2),
            &["x", "d"],
            Some("{p1:Int32}"),
            "lagInFrame(x, {p1:Int32}, d)",
        ),
        (
            WindowFunction::Lead(1),
            &["x"],
            Some("{p1:Int32}"),
            "leadInFrame(x, {p1:Int32})",
        ),
        (
            WindowFunction::FirstValue,
            &["x"],
            None,
            "first_value_respect_nulls(x)",
        ),
        (
            WindowFunction::LastValue,
            &["x"],
            None,
            "last_value_respect_nulls(x)",
        ),
        (
            WindowFunction::NthValue(2),
            &["x"],
            Some("{p1:Int32}"),
            "nth_value(x, {p1:Int32})",
        ),
    ] {
        assert_eq!(call(function, arguments, count), expected, "{function:?}");
    }
}

#[test]
fn sqn_6_1_window_aggregates_have_their_clickhouse_call() {
    for (function, arguments, expected) in [
        (WindowFunction::Sum, &["x"][..], "sum(x)"),
        (WindowFunction::Count, &["x"], "count(x)"),
        (WindowFunction::CountRows, &[], "count()"),
        (WindowFunction::Avg, &["x"], "avg(x)"),
        (WindowFunction::Min, &["x"], "min(x)"),
        (WindowFunction::Max, &["x"], "max(x)"),
    ] {
        assert_eq!(call(function, arguments, None), expected, "{function:?}");
    }
}

#[test]
fn sqn_6_3_lag_and_lead_read_the_whole_partition_and_other_functions_keep_their_frame() {
    let whole = Some("ROWS BETWEEN UNBOUNDED PRECEDING AND UNBOUNDED FOLLOWING".to_owned());
    assert_eq!(ClickHouse.window_frame(WindowFunction::Lag(1), None), whole);
    assert_eq!(
        ClickHouse.window_frame(WindowFunction::Lead(1), None),
        whole
    );
    let frame = Some("ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW".to_owned());
    assert_eq!(
        ClickHouse.window_frame(WindowFunction::Sum, frame.clone()),
        frame
    );
    assert_eq!(ClickHouse.window_frame(WindowFunction::Rank, None), None);
}

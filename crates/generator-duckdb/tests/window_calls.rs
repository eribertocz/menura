//! The window function calls of the dialect (SQN-6.1) and the frame it gives each (SQN-6.3).

use menura_generator::DialectStatements;
use menura_generator_duckdb::DuckDb;
use menura_representations::logical_plan::WindowFunction;

fn call(function: WindowFunction, arguments: &[&str], count: Option<&str>) -> String {
    let arguments: Vec<String> = arguments
        .iter()
        .map(|argument| (*argument).to_owned())
        .collect();
    DuckDb.window_call(function, &arguments, count)
}

#[test]
fn sqn_6_1_each_window_function_has_its_standard_call() {
    for (function, arguments, count, expected) in [
        (WindowFunction::RowNumber, &[][..], None, "ROW_NUMBER()"),
        (WindowFunction::Rank, &[], None, "RANK()"),
        (WindowFunction::DenseRank, &[], None, "DENSE_RANK()"),
        (WindowFunction::Ntile(3), &[], Some("$1"), "NTILE($1)"),
        (WindowFunction::PercentRank, &[], None, "PERCENT_RANK()"),
        (WindowFunction::CumeDist, &[], None, "CUME_DIST()"),
        (
            WindowFunction::Lag(2),
            &["x", "d"],
            Some("$1"),
            "LAG(x, $1, d)",
        ),
        (WindowFunction::Lead(1), &["x"], Some("$1"), "LEAD(x, $1)"),
        (WindowFunction::FirstValue, &["x"], None, "FIRST_VALUE(x)"),
        (WindowFunction::LastValue, &["x"], None, "LAST_VALUE(x)"),
        (
            WindowFunction::NthValue(2),
            &["x"],
            Some("$1"),
            "NTH_VALUE(x, $1)",
        ),
        (WindowFunction::Sum, &["x"], None, "SUM(x)"),
        (WindowFunction::Count, &["x"], None, "COUNT(x)"),
        (WindowFunction::CountRows, &[], None, "COUNT(*)"),
        (WindowFunction::Avg, &["x"], None, "AVG(x)"),
        (WindowFunction::Min, &["x"], None, "MIN(x)"),
        (WindowFunction::Max, &["x"], None, "MAX(x)"),
    ] {
        assert_eq!(call(function, arguments, count), expected, "{function:?}");
    }
}

#[test]
fn sqn_6_3_the_written_frame_is_kept() {
    let frame = Some("ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW".to_owned());
    assert_eq!(
        DuckDb.window_frame(WindowFunction::Sum, frame.clone()),
        frame
    );
    assert_eq!(DuckDb.window_frame(WindowFunction::Lag(1), None), None);
}

//! The input bounds of 1.5.0 through `core`: E0F-2.2 in every place an expression is written,
//! E1-4.5 in the SQL form, E0A-2.4 for aliases, and PLN-5.1a: no input crashes the compiler.

#![cfg(test)]

mod support;

use menura_core::{
    CompileOptions, CompileResult, Diagnostic, LoadOptions, compile, load, validate,
};
use support::{CATALOG_SCHEMA, MODEL, analyst, compile_default, error, handle, plan, query};

/// The text of the `amount` field, the `total_amount` metric and the `region_scope` row
/// policy of the shop model, as written.
const FIELD: &str = "expression: amount}";
const METRIC: &str = "SUM(orders.amount)";
const ROW_POLICY: &str = "region IN (USER_ATTRIBUTE(''regions''))";

/// 100,000 nested parentheses, 100,000 `AND` terms and 100,000 `NOT`.
fn huge_inputs() -> [String; 3] {
    let count = 100_000;
    [
        format!("{}amount{}", "(".repeat(count), ")".repeat(count)),
        vec!["amount"; count].join(" AND "),
        format!("{}amount", "NOT ".repeat(count)),
    ]
}

/// `inner` inside `count` calls of `ABS`.
fn calls(count: usize, inner: &str) -> String {
    format!("{}{inner}{}", "ABS(".repeat(count), ")".repeat(count))
}

/// `count` comparisons `term` joined by `AND`: depth `count + 1`.
fn conjunction(count: usize, term: &str) -> String {
    vec![term; count].join(" AND ")
}

/// `inner` inside `count` pairs of parentheses.
fn parenthesized(count: usize, inner: &str) -> String {
    format!("{}{inner}{}", "(".repeat(count), ")".repeat(count))
}

/// The shop model with the field, metric and row policy texts replaced (YAML single-quoted).
fn model_with(field: &str, metric: &str, row_policy: &str) -> String {
    MODEL
        .replace(FIELD, &format!("expression: '{field}'}}"))
        .replace(METRIC, &format!("'{metric}'"))
        .replace(ROW_POLICY, row_policy)
}

/// The first diagnostic of the validation of `model` that reports the depth bound.
fn depth_diagnostic(model: &str) -> Option<Diagnostic> {
    let report = validate(
        model.as_bytes(),
        CATALOG_SCHEMA.as_bytes(),
        &LoadOptions::default(),
    );
    report
        .errors
        .into_iter()
        .chain(report.warnings)
        .find(|diagnostic| diagnostic.message.contains("nested deeper than 256 levels"))
}

/// Asserts that `diagnostic` reports `E0F-02` for the expression at `pointer`.
fn assert_e0f_02_at(diagnostic: Option<Diagnostic>, pointer: &str) {
    let diagnostic = diagnostic.expect("the depth bound is reported");
    assert!(
        diagnostic.message.contains("E0F-02"),
        "{}",
        diagnostic.message
    );
    let location = diagnostic.location.expect("the diagnostic is located");
    assert_eq!(location.pointer, pointer);
}

const FIELD_POINTER: &str = "/semantic_model/0/datasets/0/fields/2/expression";
const METRIC_POINTER: &str = "/semantic_model/0/metrics/0/expression";
const ROW_POLICY_POINTER: &str = "/semantic_model/0/datasets/0/custom_extensions/0/data";

#[test]
fn e0f_2_2_depth_256_is_accepted_in_a_field_a_metric_and_a_row_policy() {
    let field = calls(255, "amount");
    let metric = format!("SUM({})", calls(254, "orders.amount"));
    let row_policy = format!("{}({ROW_POLICY})", "NOT ".repeat(252));
    assert_eq!(
        depth_diagnostic(&model_with(&field, &metric, &row_policy)),
        None
    );
}

#[test]
fn e0f_2_2_depth_257_is_e0f_02_in_a_field_a_metric_and_a_row_policy() {
    let field = calls(256, "amount");
    assert_e0f_02_at(
        depth_diagnostic(&model_with(&field, METRIC, ROW_POLICY)),
        FIELD_POINTER,
    );
    let metric = format!("SUM({})", calls(255, "orders.amount"));
    assert_e0f_02_at(
        depth_diagnostic(&model_with("amount", &metric, ROW_POLICY)),
        METRIC_POINTER,
    );
    let row_policy = format!("{}({ROW_POLICY})", "NOT ".repeat(253));
    assert_e0f_02_at(
        depth_diagnostic(&model_with("amount", METRIC, &row_policy)),
        ROW_POLICY_POINTER,
    );
}

#[test]
fn e0f_2_2_huge_inputs_are_e0f_02_in_a_field_a_metric_and_a_row_policy() {
    for huge in huge_inputs() {
        assert_e0f_02_at(
            depth_diagnostic(&model_with(&huge, METRIC, ROW_POLICY)),
            FIELD_POINTER,
        );
        assert_e0f_02_at(
            depth_diagnostic(&model_with("amount", &huge, ROW_POLICY)),
            METRIC_POINTER,
        );
        assert_e0f_02_at(
            depth_diagnostic(&model_with("amount", METRIC, &huge)),
            ROW_POLICY_POINTER,
        );
    }
}

/// The wide-table query of `total_amount` by region with `filter` as its `filter`, or as its
/// first `filters` item.
fn filtered(filter: &str, as_item: bool) -> String {
    let filter = serde_json::to_string(filter).expect("a string serializes");
    let member = if as_item {
        format!(
            r#""nonportable_extensions": [{{"vendor_name": "MENURA", "data": {{"namespace": "menura", "version": 1, "filters": [{filter}]}}}}]"#
        )
    } else {
        format!(r#""filter": {filter}"#)
    };
    query(&format!(
        r#"{{"dimensions": ["orders.region"], "metrics": ["total_amount"], {member}}}"#
    ))
}

/// The SQL-form query with `condition` as its `WHERE`.
fn sql_where(condition: &str) -> String {
    let sql = serde_json::to_string(&format!(
        "SELECT region, AGG(total_amount) AS total FROM shop.orders WHERE {condition} GROUP BY region"
    ))
    .expect("a string serializes");
    format!(
        r#"{{"contract": "menura.query", "contract_version": "1.1.0", "time_zone": "UTC", "sql": {sql}}}"#
    )
}

/// Asserts that `result` is the compile error `code` at `pointer` of the query.
fn assert_query_error(result: CompileResult, code: &str, pointer: &str) {
    let document = error(result);
    let first = &document.errors[0];
    assert_eq!(first.code, code, "{}", first.message);
    let location = first.location.as_ref().expect("the error is located");
    assert_eq!(location.pointer, pointer);
}

const FILTERS_ITEM_POINTER: &str = "/query/nonportable_extensions/0/data/filters/0";

#[test]
fn e0f_2_2_a_query_filter_deeper_than_256_levels_is_e0f_02() {
    let handle = handle();
    let accepted = conjunction(255, "orders.amount > 0");
    let rejected = conjunction(256, "orders.amount > 0");
    for (as_item, pointer) in [(false, "/query/filter"), (true, FILTERS_ITEM_POINTER)] {
        plan(compile_default(
            &handle,
            &filtered(&accepted, as_item),
            &analyst(),
        ));
        let result = compile_default(&handle, &filtered(&rejected, as_item), &analyst());
        assert_query_error(result, "E0F-02", pointer);
        for huge in huge_inputs() {
            let result = compile_default(&handle, &filtered(&huge, as_item), &analyst());
            assert_query_error(result, "E0F-02", pointer);
        }
    }
}

#[test]
fn e1_4_5_a_sql_expression_deeper_than_256_levels_is_eqry_05_at_sql() {
    let handle = handle();
    let accepted = sql_where(&conjunction(255, "amount > 0"));
    plan(compile_default(&handle, &accepted, &analyst()));
    let rejected = sql_where(&conjunction(256, "amount > 0"));
    assert_query_error(
        compile_default(&handle, &rejected, &analyst()),
        "EQRY-05",
        "/sql",
    );
    for huge in huge_inputs() {
        let result = compile_default(&handle, &sql_where(&huge), &analyst());
        assert_query_error(result, "EQRY-05", "/sql");
    }
}

#[test]
fn e1_4_5_the_message_gives_where_reading_stopped() {
    let rejected = sql_where(&parenthesized(300, "amount > 0"));
    let document = error(compile_default(&handle(), &rejected, &analyst()));
    let message = &document.errors[0].message;
    assert!(
        message.contains("nested deeper than 256 levels"),
        "{message}"
    );
    assert!(message.contains("line 1, column"), "{message}");
}

/// Loads the shop model with expressions 256 levels deep in its field, metric and row policy,
/// then compiles a wide-table query and a SQL query whose filters are 256 levels deep.
fn compile_depth_256_everywhere() {
    let field = calls(255, "amount");
    let metric = format!("SUM({})", calls(254, "orders.amount"));
    let row_policy = format!("{}({ROW_POLICY})", "NOT ".repeat(252));
    let model = model_with(&field, &metric, &row_policy);
    let handle = load(
        model.as_bytes(),
        CATALOG_SCHEMA.as_bytes(),
        None,
        &LoadOptions::default(),
    )
    .expect("the model loads");
    let filter = format!("{} > 0", calls(254, "orders.amount"));
    let item = conjunction(255, "orders.region = 'NORTH'");
    let wide = query(&format!(
        r#"{{"dimensions": ["orders.region"], "metrics": ["total_amount"], "filter": "{filter}",
            "nonportable_extensions": [{{"vendor_name": "MENURA", "data": {{"namespace": "menura",
            "version": 1, "filters": ["{item}"]}}}}]}}"#
    ));
    let sql = sql_where(&format!("{} > 0", calls(254, "amount")));
    for query in [wide, sql] {
        let result = compile(
            &handle,
            query.as_bytes(),
            analyst().as_bytes(),
            &CompileOptions::default(),
        )
        .result;
        plan(result);
    }
}

#[test]
fn e0f_2_2_every_stage_compiles_depth_256_on_a_thread_with_a_2_mib_stack() {
    std::thread::Builder::new()
        .stack_size(2 * 1024 * 1024)
        .spawn(compile_depth_256_everywhere)
        .expect("the thread starts")
        .join()
        .expect("the compilation ends without overflowing the stack");
}

#[test]
fn pln_5_1a_huge_inputs_never_give_an_internal_error() {
    let handle = handle();
    for huge in huge_inputs() {
        for query in [
            filtered(&huge, false),
            filtered(&huge, true),
            sql_where(&huge),
        ] {
            let document = error(compile_default(&handle, &query, &analyst()));
            assert!(
                document
                    .errors
                    .iter()
                    .all(|error| error.code != "E_INTERNAL")
            );
        }
    }
}

#[test]
fn e0a_2_4_aliases_that_add_more_than_a_million_nodes_are_e0a_02_at_the_alias() {
    let items = vec!["x"; 999].join(", ");
    let aliases = vec!["*nodes"; 1_001].join(", ");
    let model = format!("{MODEL}expansion: {{anchor: &nodes [{items}], aliases: [{aliases}]}}\n");
    let report = validate(
        model.as_bytes(),
        CATALOG_SCHEMA.as_bytes(),
        &LoadOptions::default(),
    );
    let first = &report.errors[0];
    assert_eq!(first.code, "E0A-02");
    let location = first.location.as_ref().expect("the error is located");
    let line = u64::try_from(MODEL.lines().count() + 1).expect("the line fits");
    assert_eq!(location.line, Some(line));
}

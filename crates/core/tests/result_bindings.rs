//! The SQL and JSON result bindings of a wide-table query through `compile` and `explain`
//! (QRY-8.1 to QRY-8.5, E4-9.3, E6-4.16, E6-7.17, PLN-1 `result_schema.expression`), over the
//! model of the conformance cases of QRY-8.

mod support;

use menura_core::{
    CompileOptions, CompileRequest, CompileResult, CompiledPlanDocument, Diagnostic, Dialect,
    Handle, LoadOptions, OssieFormat, ResultBinding, compile, compile_request, explain,
    explain_request, parse_compile_options, parse_compile_request,
};
use serde_json::{Value, json};
use support::{error, handle_with, plan};

const MODEL: &str = include_str!("../../../conformance/models/qry-result-bindings/model.yaml");
const CATALOG_SCHEMA: &str =
    include_str!("../../../conformance/models/qry-result-bindings/catalog-schema.json");
const CONTEXT: &str =
    include_str!("../../../conformance/models/qry-result-bindings/contexts/analyst.json");

fn handle() -> Handle {
    let options = LoadOptions {
        ossie_format: OssieFormat::Development,
        ..LoadOptions::default()
    };
    handle_with(MODEL, CATALOG_SCHEMA, None, &options)
}

/// A query document of contract 1.4.0 whose `query` member is `query`.
fn wide_table(query: &Value) -> String {
    json!({"contract": "menura.query", "contract_version": "1.4.0", "time_zone": "UTC",
           "query": query})
    .to_string()
}

fn compiled(query: &str, binding: ResultBinding, dialect: Dialect) -> CompileResult {
    let options = CompileOptions {
        dialect,
        ..CompileOptions::default()
    };
    let request = CompileRequest::new(options, binding);
    compile_request(&handle(), query.as_bytes(), CONTEXT.as_bytes(), &request).result
}

fn compiled_plan(query: &Value, binding: ResultBinding) -> CompiledPlanDocument {
    plan(compiled(&wide_table(query), binding, Dialect::Duckdb))
}

fn names(plan: &CompiledPlanDocument) -> Vec<&str> {
    plan.result_schema
        .iter()
        .map(|column| column.name.as_str())
        .collect()
}

fn expressions(plan: &CompiledPlanDocument) -> Vec<Option<&str>> {
    plan.result_schema
        .iter()
        .map(|column| column.expression.as_deref())
        .collect()
}

/// The first error of a query that does not compile, as its code and pointer.
fn first_error(result: CompileResult) -> (String, String) {
    let first: Diagnostic = error(result).errors.remove(0);
    let pointer = first
        .location
        .map(|location| location.pointer)
        .unwrap_or_default();
    (first.code, pointer)
}

/// The text of the outermost `SELECT` of `sql`.
fn outer_select(sql: &str) -> &str {
    sql.rfind("\nSELECT").map_or(sql, |start| &sql[start..])
}

/// Three dimension and metric outputs named `customer_id`.
fn equal_names() -> Value {
    json!({"dimensions": ["customers.customer_id", "orders.customer_id"],
           "metrics": [{"metric": "orders.total_amount", "alias": "customer_id"}]})
}

#[test]
fn qry_8_1_equal_output_names_compile_under_the_sql_binding() {
    let plan = compiled_plan(&equal_names(), ResultBinding::Sql);
    assert_eq!(names(&plan), vec!["customer_id"; 3]);
    assert_eq!(expressions(&plan), vec![None; 3]);
}

#[test]
fn e6_4_16_the_outer_select_names_each_column_by_its_result_name() {
    let plan = compiled_plan(&equal_names(), ResultBinding::Sql);
    let outer = outer_select(&plan.sql);
    assert_eq!(outer.matches(r#" AS "customer_id""#).count(), 3, "{outer}");
    let distinct = compiled_plan(
        &json!({"dimensions": ["customers.region"], "metrics": ["orders.total_amount"]}),
        ResultBinding::Sql,
    );
    let outer = outer_select(&distinct.sql);
    assert!(!outer.contains(" AS "), "{outer}");
    assert!(outer.contains(r#""region""#) && outer.contains(r#""total_amount""#));
}

#[test]
fn qry_8_2_an_order_by_output_that_matches_two_outputs_is_ambiguous() {
    let mut query = equal_names();
    query["nonportable_extensions"] = json!([{"vendor_name": "MENURA",
        "data": {"namespace": "menura", "version": 1,
                 "order_by": [{"output": "CUSTOMER_ID", "direction": "asc", "nulls": "last"}]}}]);
    let (code, pointer) = first_error(compiled(
        &wide_table(&query),
        ResultBinding::Sql,
        Dialect::Duckdb,
    ));
    assert_eq!(code, "EQRY-10");
    assert_eq!(pointer, "/query/nonportable_extensions/0/data/order_by/0");
}

#[test]
fn qry_8_3_the_json_binding_names_columns_by_their_reference_in_the_model() {
    let query = json!({
        "dimensions": [{"field": "customers.region", "alias": "area"}],
        "metrics": ["ORDERS.Total_Amount", {"metric": "returns.total_amount", "alias": "returned"},
                    "\"Order Lines\".TOTAL", "order_count"]
    });
    let plan = compiled_plan(&query, ResultBinding::Json);
    assert_eq!(
        names(&plan),
        vec![
            "area",
            "orders.total_amount",
            "returned",
            "\"Order Lines\".total",
            "Order_Count"
        ]
    );
    assert_eq!(
        expressions(&plan),
        vec![
            Some("customers.region"),
            Some("orders.total_amount"),
            Some("returns.total_amount"),
            Some("\"Order Lines\".total"),
            Some("Order_Count")
        ]
    );
    let lineage: Vec<&str> = plan
        .lineage
        .iter()
        .map(|entry| entry.output.as_str())
        .collect();
    assert_eq!(lineage, names(&plan));
    assert!(outer_select(&plan.sql).contains(r#""""Order Lines"".total""#));
}

#[test]
fn qry_8_3_explain_returns_the_result_schema_of_the_json_binding() {
    let query = wide_table(&json!({"dimensions": ["customers.region"],
                                   "metrics": ["orders.total_amount"]}));
    let request = CompileRequest::new(CompileOptions::default(), ResultBinding::Json);
    let compiled =
        plan(compile_request(&handle(), query.as_bytes(), CONTEXT.as_bytes(), &request).result);
    let explained = plan(explain_request(
        &handle(),
        query.as_bytes(),
        CONTEXT.as_bytes(),
        &request,
    ));
    assert_eq!(explained.result_schema, compiled.result_schema);
    assert_eq!(
        expressions(&explained),
        vec![Some("customers.region"), Some("orders.total_amount")]
    );
}

#[test]
fn e4_9_3_equal_names_in_the_json_binding_collide_at_the_later_output() {
    let query = json!({"dimensions": ["customers.region"],
                       "metrics": ["orders.total_amount", "Orders.Total_Amount"]});
    let (code, pointer) = first_error(compiled(
        &wide_table(&query),
        ResultBinding::Json,
        Dialect::Duckdb,
    ));
    assert_eq!(code, "E_NAME_COLLISION");
    assert_eq!(pointer, "/query/metrics/1");
    let sql = compiled_plan(&query, ResultBinding::Sql);
    assert_eq!(names(&sql), vec!["region", "total_amount", "Total_Amount"]);
}

#[test]
fn qry_8_4_an_alias_collides_with_a_reference_in_the_json_binding() {
    let query = json!({"dimensions": [{"field": "customers.region", "alias": "orders.total_amount"}],
                       "metrics": ["orders.total_amount"]});
    let (code, pointer) = first_error(compiled(
        &wide_table(&query),
        ResultBinding::Json,
        Dialect::Duckdb,
    ));
    assert_eq!(code, "E_NAME_COLLISION");
    assert_eq!(pointer, "/query/metrics/0");
}

#[test]
fn qry_8_4_an_earlier_error_comes_before_the_json_collision() {
    let query = json!({"dimensions": [{"field": "customers.region", "alias": "x"}],
                       "metrics": [{"metric": "orders.total_amount", "alias": "X"}],
                       "filters": ["orders.amount > 20 AND customers.region IS NULL"]});
    let (code, _) = first_error(compiled(
        &wide_table(&query),
        ResultBinding::Json,
        Dialect::Duckdb,
    ));
    assert_eq!(code, "E_CROSS_DATASET_FILTER");
}

#[test]
fn qry_8_5_the_sql_form_has_no_json_binding() {
    let query = json!({"contract": "menura.query", "contract_version": "1.4.0",
        "time_zone": "UTC",
        "sql": "SELECT o.customer_id AS c, AGG(o.total_amount) AS t \
                FROM qry_result_bindings.orders AS o GROUP BY 1"});
    let (code, pointer) = first_error(compiled(
        &query.to_string(),
        ResultBinding::Json,
        Dialect::Duckdb,
    ));
    assert_eq!(code, "E_INVALID_QUERY");
    assert_eq!(pointer, "/sql");
}

#[test]
fn e6_7_17_clickhouse_declines_equal_output_names_at_the_later_output() {
    let (code, pointer) = first_error(compiled(
        &wide_table(&equal_names()),
        ResultBinding::Sql,
        Dialect::Clickhouse,
    ));
    assert_eq!(code, "E_UNSUPPORTED_QUERY");
    assert_eq!(pointer, "/query/dimensions/1");
    let distinct = json!({"dimensions": ["customers.customer_id"],
                          "metrics": [{"metric": "orders.total_amount", "alias": "total"}]});
    let plan = plan(compiled(
        &wide_table(&distinct),
        ResultBinding::Sql,
        Dialect::Clickhouse,
    ));
    assert_eq!(names(&plan), vec!["customer_id", "total"]);
}

#[test]
fn qry_8_1_the_compile_option_result_binding_is_read_from_json() {
    let json = parse_compile_request(br#"{"result_binding": "json", "audit": true}"#).unwrap();
    assert_eq!(json.result_binding, ResultBinding::Json);
    assert!(json.options.audit);
    let sql = CompileRequest::from_json(br#"{"result_binding": "sql"}"#).unwrap();
    assert_eq!(sql, CompileRequest::default());
    let wrong = CompileRequest::from_json(br#"{"result_binding": "xml"}"#).unwrap_err();
    assert!(wrong.to_string().contains("`sql` or `json`"), "{wrong}");
    let unknown = CompileRequest::from_json(br#"{"binding": "json"}"#).unwrap_err();
    assert!(
        unknown.to_string().contains("`result_binding`"),
        "{unknown}"
    );
    let not_an_option = CompileRequest::from_json(br#"{"max_rows": 0}"#).unwrap_err();
    assert!(
        not_an_option.to_string().contains("`max_rows`"),
        "{not_an_option}"
    );
    assert!(CompileRequest::from_json(b"[]").is_err());
}

#[test]
fn qry_8_1_compile_options_keep_the_members_of_1_6_and_their_sql_binding() {
    let error = parse_compile_options(br#"{"result_binding": "json"}"#).unwrap_err();
    assert!(error.to_string().contains("`result_binding`"), "{error}");
    let query = wide_table(&json!({"dimensions": ["customers.region"]}));
    let options = CompileOptions::default();
    let compiled = plan(compile(&handle(), query.as_bytes(), CONTEXT.as_bytes(), &options).result);
    let request = CompileRequest::new(options.clone(), ResultBinding::Sql);
    let requested =
        plan(compile_request(&handle(), query.as_bytes(), CONTEXT.as_bytes(), &request).result);
    assert_eq!(compiled, requested);
    assert_eq!(expressions(&compiled), vec![None]);
    let explained = plan(explain(
        &handle(),
        query.as_bytes(),
        CONTEXT.as_bytes(),
        &options,
    ));
    assert_eq!(explained.result_schema, compiled.result_schema);
}

#[test]
fn e6_4_16_internal_column_names_never_take_a_result_name() {
    let query = json!({
        "dimensions": [{"field": "customers.customer_id", "alias": "MENURA_OUTPUT_1"},
                       "orders.customer_id"],
        "metrics": [{"metric": "orders.total_amount", "alias": "customer_id"}]
    });
    let plan = compiled_plan(&query, ResultBinding::Sql);
    assert_eq!(
        names(&plan),
        vec!["MENURA_OUTPUT_1", "customer_id", "customer_id"]
    );
    let outer = outer_select(&plan.sql);
    assert!(
        outer.contains(r#""menura_output_1_" AS "MENURA_OUTPUT_1""#),
        "{outer}"
    );
    assert!(
        outer.contains(r#""menura_output_2" AS "customer_id""#),
        "{outer}"
    );
}

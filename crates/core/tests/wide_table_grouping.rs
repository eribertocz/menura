//! The outputs and checks of a wide-table query with the extension `grouping_sets` (SQG-9),
//! over the `ctx-to-date` conformance model.

use menura_core::{
    CompileOptions, CompileRequest, CompileResult, Handle, LoadOptions, ResultBinding,
    compile_request, load,
};
use serde_json::{Value, json};

const MODEL: &[u8] = include_bytes!("../../../conformance/models/ctx-to-date/model.yaml");
const CATALOG_SCHEMA: &[u8] =
    include_bytes!("../../../conformance/models/ctx-to-date/catalog-schema.json");
const ANALYST: &[u8] =
    include_bytes!("../../../conformance/models/ctx-to-date/contexts/analyst.json");

const EXTENSION: &str = "/query/nonportable_extensions/0/data";

fn handle() -> Result<Handle, String> {
    load(MODEL, CATALOG_SCHEMA, None, &LoadOptions::default()).map_err(|error| format!("{error:?}"))
}

/// The query over `dimensions` and the metric `sales`, with the extension data `data`.
fn query(dimensions: &Value, data: &Value) -> Result<Vec<u8>, String> {
    let mut extension = json!({"namespace": "menura", "version": 1});
    if let (Some(extension), Some(data)) = (extension.as_object_mut(), data.as_object()) {
        extension.extend(data.clone());
    }
    serde_json::to_vec(&json!({
        "contract": "menura.query",
        "contract_version": "1.5.0",
        "time_zone": "UTC",
        "query": {
            "dimensions": dimensions,
            "metrics": [{"metric": "sales", "alias": "sales"}],
            "nonportable_extensions": [{"vendor_name": "MENURA", "data": extension}],
        },
    }))
    .map_err(|error| error.to_string())
}

fn compiled(query: &[u8], binding: ResultBinding) -> Result<CompileResult, String> {
    let request = CompileRequest::new(CompileOptions::default(), binding);
    Ok(compile_request(&handle()?, query, ANALYST, &request).result)
}

/// The code and pointer of the first error of `query`.
fn first_error(query: &[u8], binding: ResultBinding) -> Result<(String, String), String> {
    let CompileResult::Error(error) = compiled(query, binding)? else {
        return Err("the query compiles".to_owned());
    };
    let diagnostic = error.errors.first().ok_or("an error without diagnostic")?;
    let pointer = diagnostic
        .location
        .as_ref()
        .map(|location| location.pointer.clone())
        .unwrap_or_default();
    Ok((diagnostic.code.clone(), pointer))
}

#[test]
fn sqg_9_3_the_grouping_output_is_a_metric_integer_never_null_after_the_metrics() {
    let query = query(
        &json!(["customers.region", "orders.order_date"]),
        &json!({"grouping_sets": {"sets": [["region", "order_date"], ["region"]], "output": "g"}}),
    )
    .unwrap();
    let CompileResult::Plan(plan) = compiled(&query, ResultBinding::Sql).unwrap() else {
        panic!("the query compiles");
    };
    let columns: Vec<(String, String)> = plan
        .result_schema
        .iter()
        .map(|column| (column.name.clone(), format!("{:?}", column.role)))
        .collect();
    assert_eq!(
        columns,
        vec![
            ("region".to_owned(), "Dimension".to_owned()),
            ("order_date".to_owned(), "Dimension".to_owned()),
            ("sales".to_owned(), "Metric".to_owned()),
            ("g".to_owned(), "Metric".to_owned()),
        ]
    );
    // `order_date` is absent from the set (region); `g` is a lone GROUPING term.
    assert!(plan.result_schema[1].nullable);
    assert!(!plan.result_schema[3].nullable);
    assert!(format!("{:?}", plan.result_schema[3].logical_type).starts_with("Integer"));
}

#[test]
fn sqg_9_4_more_than_31_dimensions_is_eqry_05_at_grouping_sets() {
    let dimensions: Vec<Value> = (0..32)
        .map(|index| json!({"field": "customers.region", "alias": format!("region_{index}")}))
        .collect();
    let query = query(
        &Value::Array(dimensions),
        &json!({"grouping_sets": {"sets": [[]], "output": "g"}}),
    )
    .unwrap();
    assert_eq!(
        first_error(&query, ResultBinding::Sql).unwrap(),
        ("EQRY-05".to_owned(), format!("{EXTENSION}/grouping_sets"))
    );
}

#[test]
fn sqg_9_4_the_name_check_comes_before_the_repeated_name_check() {
    let query = query(
        &json!(["customers.region"]),
        &json!({"grouping_sets": {"sets": [["region", "region"], ["country"]], "output": "g"}}),
    )
    .unwrap();
    assert_eq!(
        first_error(&query, ResultBinding::Sql).unwrap(),
        (
            "EQRY-10".to_owned(),
            format!("{EXTENSION}/grouping_sets/sets/1/0")
        )
    );
}

#[test]
fn sqg_9_3_the_grouping_output_takes_part_in_the_json_name_check() {
    let query = query(
        &json!(["customers.region"]),
        &json!({"grouping_sets": {"sets": [["region"], []], "output": "customers.region"}}),
    )
    .unwrap();
    assert_eq!(
        first_error(&query, ResultBinding::Json).unwrap(),
        (
            "E_NAME_COLLISION".to_owned(),
            format!("{EXTENSION}/grouping_sets/output")
        )
    );
}

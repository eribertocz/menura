//! Unit tests of the JSON result binding of `executeJson` cases (EXE-3.5, CS-4.4).

use duckdb::types::Decimal;
use menura_contracts::types::common::{FloatBits, IntegerBits};
use menura_contracts::types::compiled_plan::ColumnRole;
use serde_json::json;

use super::*;

fn column(name: &str, expression: Option<&str>, logical_type: LogicalType) -> ResultColumn {
    ResultColumn {
        name: name.to_owned(),
        role: ColumnRole::Metric,
        logical_type,
        physical_type: String::new(),
        nullable: true,
        expression: expression.map(str::to_owned),
    }
}

fn schema() -> Vec<ResultColumn> {
    vec![
        column("area", Some("customers.region"), LogicalType::Text),
        column(
            "orders.total_amount",
            Some("orders.total_amount"),
            LogicalType::Decimal {
                precision: 38,
                scale: 2,
            },
        ),
        column(
            "ratio",
            Some("ratio"),
            LogicalType::Float {
                bits: FloatBits::SixtyFour,
            },
        ),
        column(
            "rank",
            None,
            LogicalType::Integer {
                bits: IntegerBits::SixtyFour,
                signed: true,
            },
        ),
    ]
}

fn rows() -> Vec<Vec<EngineValue>> {
    vec![
        vec![
            EngineValue::Text("EAST".to_owned()),
            EngineValue::Decimal(Decimal::new(38, 2, 35000).unwrap()),
            EngineValue::Double(162.504),
            EngineValue::BigInt(1),
        ],
        vec![
            EngineValue::Text("NORTH".to_owned()),
            EngineValue::Null,
            EngineValue::Null,
            EngineValue::BigInt(2),
        ],
    ]
}

fn expected(rows: &serde_json::Value) -> JsonResult {
    JsonResult {
        columns: written_result(&schema(), &[]).unwrap().columns,
        rows: rows
            .as_array()
            .unwrap()
            .iter()
            .map(|row| row.as_object().unwrap().clone())
            .collect(),
    }
}

#[test]
fn exe_3_5_writes_one_column_per_result_column_and_one_object_per_row() {
    let written = written_result(&schema(), &rows()).unwrap();
    assert_eq!(
        written.columns[0],
        JsonColumn {
            name: "area".to_owned(),
            expression: Some("customers.region".to_owned())
        }
    );
    assert_eq!(written.columns[3].expression, None);
    assert_eq!(
        Value::Object(written.rows[0].clone()),
        json!({"area": "EAST", "orders.total_amount": 350, "ratio": 162.504, "rank": 1})
    );
    assert_eq!(
        Value::Object(written.rows[1].clone()),
        json!({"area": "NORTH", "orders.total_amount": null, "ratio": null, "rank": 2})
    );
}

#[test]
fn exe_3_5_writes_a_boolean_as_a_json_boolean() {
    let schema = [column("flag", Some("d.flag"), LogicalType::Boolean)];
    let written = written_result(&schema, &[vec![EngineValue::Boolean(true)]]).unwrap();
    assert_eq!(
        Value::Object(written.rows[0].clone()),
        json!({"flag": true})
    );
    assert!(written_result(&schema, &[vec![]]).is_err());
}

#[test]
fn cs_4_4_json_rows_match_as_multisets_with_numbers_rounded_for_floats() {
    let written = written_result(&schema(), &rows()).unwrap();
    let wanted = expected(&json!([
        {"area": "NORTH", "orders.total_amount": null, "ratio": null, "rank": 2},
        {"area": "EAST", "orders.total_amount": 350, "ratio": 162.50, "rank": 1}
    ]));
    assert_eq!(json_result_mismatch(&schema(), &written, &wanted), None);
}

#[test]
fn cs_4_4_json_rows_that_differ_fail() {
    let written = written_result(&schema(), &rows()).unwrap();
    let wrong_value = expected(&json!([
        {"area": "NORTH", "orders.total_amount": null, "ratio": null, "rank": 2},
        {"area": "EAST", "orders.total_amount": 351, "ratio": 162.50, "rank": 1}
    ]));
    assert!(json_result_mismatch(&schema(), &written, &wrong_value).is_some());
    let missing_row = expected(&json!([
        {"area": "EAST", "orders.total_amount": 350, "ratio": 162.50, "rank": 1}
    ]));
    assert!(json_result_mismatch(&schema(), &written, &missing_row).is_some());
    let wrong_key = expected(&json!([
        {"area": "NORTH", "orders.total_amount": null, "ratio": null, "rank": 2},
        {"AREA": "EAST", "orders.total_amount": 350, "ratio": 162.50, "rank": 1}
    ]));
    assert!(json_result_mismatch(&schema(), &written, &wrong_key).is_some());
}

#[test]
fn cs_4_4_json_columns_are_compared_by_position_on_name_and_expression() {
    let written = written_result(&schema(), &rows()).unwrap();
    let mut wanted = expected(&json!([
        {"area": "NORTH", "orders.total_amount": null, "ratio": null, "rank": 2},
        {"area": "EAST", "orders.total_amount": 350, "ratio": 162.50, "rank": 1}
    ]));
    wanted.columns[1].expression = Some("ORDERS.Total_Amount".to_owned());
    let reason = json_result_mismatch(&schema(), &written, &wanted).unwrap();
    assert!(reason.contains("JSON columns"), "{reason}");
    wanted.columns.swap(0, 1);
    assert!(json_result_mismatch(&schema(), &written, &wanted).is_some());
}

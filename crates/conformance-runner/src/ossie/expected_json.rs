//! The expected JSON result of an `executeJson` case (CS-4.4, "Expected JSON result"): the text
//! between `{_|` and `|_}` of its expected value, a JSON object with `columns` and `rows` (Apache
//! Ossie Layer 3 section 3.8.2).

use serde_json::{Map, Value};

use crate::ossie::script_text::{OutputPart, raw_closing, raw_opening};

/// A column of a JSON result: its `name`, and its `expression` when it has one. `sql_name` is
/// optional in section 3.8.2 and is not compared, so it is not kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonColumn {
    /// The name the rows map to the column's values.
    pub name: String,
    /// The reference of the column in the spelling of the model (QRY-8.3).
    pub expression: Option<String>,
}

/// A result in the JSON result binding: its columns in order, and its rows, each an object from
/// column names to values.
#[derive(Debug, Clone, PartialEq)]
pub struct JsonResult {
    /// The columns, in order.
    pub columns: Vec<JsonColumn>,
    /// The rows.
    pub rows: Vec<Map<String, Value>>,
}

/// The expected JSON result in `output`, the expected output of an `executeJson` case.
///
/// # Errors
///
/// Returns why `output` holds no single raw string with a JSON result: none, several, or one
/// whose text is not a JSON object with `columns` and `rows` as section 3.8.2 writes them.
pub(crate) fn expected_json(output: &[OutputPart]) -> Result<JsonResult, String> {
    let values: Vec<&String> = output
        .iter()
        .filter_map(|part| match part {
            OutputPart::Value(text) => Some(text),
            _ => None,
        })
        .collect();
    let [text] = values.as_slice() else {
        return Err("the case has no single expected JSON result".to_owned());
    };
    let document = raw_text(text)?;
    let value: Value = serde_json::from_str(document)
        .map_err(|error| format!("the expected JSON result is not JSON: {error}"))?;
    json_result(&value)
}

/// The text between the fences of the raw string that starts `text`.
fn raw_text(text: &str) -> Result<&str, String> {
    let not_raw = || "the expected JSON result is not a raw string `{_| … |_}`".to_owned();
    let tag = raw_opening(text).ok_or_else(not_raw)?;
    let body = text.get(tag.len() + 2..).ok_or_else(not_raw)?;
    let end = body.find(&raw_closing(&tag)).ok_or_else(not_raw)?;
    Ok(&body[..end])
}

/// The JSON result `value` holds.
fn json_result(value: &Value) -> Result<JsonResult, String> {
    let malformed = |what: &str| format!("the expected JSON result has {what}");
    let columns = value
        .get("columns")
        .and_then(Value::as_array)
        .ok_or_else(|| malformed("no `columns` array"))?
        .iter()
        .map(|column| {
            let name = column.get("name").and_then(Value::as_str);
            let expression = column.get("expression");
            match (name, expression) {
                (Some(name), None) => Ok(JsonColumn {
                    name: name.to_owned(),
                    expression: None,
                }),
                (Some(name), Some(Value::String(expression))) => Ok(JsonColumn {
                    name: name.to_owned(),
                    expression: Some(expression.clone()),
                }),
                _ => Err(malformed("a column without a text `name` and `expression`")),
            }
        })
        .collect::<Result<Vec<_>, _>>()?;
    let rows = value
        .get("rows")
        .and_then(Value::as_array)
        .ok_or_else(|| malformed("no `rows` array"))?
        .iter()
        .map(|row| {
            row.as_object()
                .cloned()
                .ok_or_else(|| malformed("a row that is not an object"))
        })
        .collect::<Result<Vec<_>, _>>()?;
    Ok(JsonResult { columns, rows })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn value(text: &str) -> Vec<OutputPart> {
        vec![OutputPart::Value(text.to_owned())]
    }

    #[test]
    fn cs_4_4_reads_the_expected_json_result_between_the_fences() {
        let text = "{_|\n{\"columns\": [{\"name\": \"area\", \"expression\": \"customers.region\", \
                    \"sql_name\": \"area\"}, {\"name\": \"r\"}],\n\"rows\": [{\"area\": \"EAST\", \
                    \"r\": 1}]}\n|_} : string";
        let result = expected_json(&value(text)).unwrap();
        assert_eq!(
            result.columns,
            vec![
                JsonColumn {
                    name: "area".to_owned(),
                    expression: Some("customers.region".to_owned())
                },
                JsonColumn {
                    name: "r".to_owned(),
                    expression: None
                }
            ]
        );
        assert_eq!(
            Value::Object(result.rows[0].clone()),
            json!({"area": "EAST", "r": 1})
        );
    }

    #[test]
    fn cs_4_4_rejects_an_expected_json_result_that_is_not_one() {
        assert!(expected_json(&[]).is_err());
        assert!(expected_json(&value("plain text")).is_err());
        assert!(expected_json(&value("{_|\nnot json\n|_} : string")).is_err());
        assert!(expected_json(&value("{_|\n{\"rows\": []}\n|_} : string")).is_err());
        assert!(expected_json(&value("{_|\n{\"columns\": [], \"rows\": [1]}\n|_}")).is_err());
        let both = [value("{_|\n{}\n|_}"), value("{_|\n{}\n|_}")].concat();
        assert!(expected_json(&both).is_err());
    }
}

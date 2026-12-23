//! Compares the rows of a plan with the expected table of an Apache Ossie case (CS-4.4,
//! "Comparison"): columns by position with headers compared case-insensitively, rows as multisets
//! and in order when the query orders them, and each value with its cell by the type of its
//! column.

use duckdb::types::Value;
use menura_contracts::types::compiled_plan::ResultColumn;

use crate::cells::{Cell, describe_rows, exact_of_text};
use crate::ossie::expected::ExpectedTable;
use crate::ossie::ost_text::comparable_cell;

/// Why the rows a plan with `schema` returned differ from `expected`, or `None` when they match.
/// `ordered` says whether the row order is compared too.
pub(crate) fn rows_mismatch(
    schema: &[ResultColumn],
    actual: &[Vec<Value>],
    expected: &ExpectedTable,
    ordered: bool,
) -> Option<String> {
    let names: Vec<&str> = schema.iter().map(|column| column.name.as_str()).collect();
    let same_names = names.len() == expected.columns.len()
        && names
            .iter()
            .zip(&expected.columns)
            .all(|(name, wanted)| name.eq_ignore_ascii_case(wanted));
    if !same_names {
        return Some(format!(
            "the output names are [{}], expected [{}]",
            names.join(", "),
            expected.columns.join(", ")
        ));
    }
    let actual = match cells_of(schema, actual) {
        Ok(cells) => cells,
        Err(reason) => return Some(reason),
    };
    let matched = actual.len() == expected.rows.len()
        && if ordered {
            actual
                .iter()
                .zip(&expected.rows)
                .all(|(row, wanted)| row_matches(row, wanted))
        } else {
            same_multiset(&actual, &expected.rows)
        };
    (!matched).then(|| {
        format!(
            "the plan returns {}, expected {}",
            describe_rows(&actual),
            describe_expected(&expected.rows)
        )
    })
}

/// The rows as the cells they are compared as, each value read by the type of its column.
fn cells_of(schema: &[ResultColumn], rows: &[Vec<Value>]) -> Result<Vec<Vec<Cell>>, String> {
    rows.iter()
        .map(|row| {
            if row.len() != schema.len() {
                return Err(format!(
                    "a row has {} columns, but the result schema has {}",
                    row.len(),
                    schema.len()
                ));
            }
            row.iter()
                .zip(schema)
                .map(|(value, column)| comparable_cell(value, &column.logical_type))
                .collect()
        })
        .collect()
}

/// Whether every expected row matches its own actual row, duplicates included.
fn same_multiset(actual: &[Vec<Cell>], expected: &[Vec<Option<String>>]) -> bool {
    let mut unused: Vec<&Vec<Cell>> = actual.iter().collect();
    expected.iter().all(|wanted| {
        let found = unused.iter().position(|row| row_matches(row, wanted));
        found.map(|index| unused.swap_remove(index)).is_some()
    })
}

fn row_matches(actual: &[Cell], expected: &[Option<String>]) -> bool {
    actual.len() == expected.len()
        && actual
            .iter()
            .zip(expected)
            .all(|(value, cell)| value_matches(value, cell.as_deref()))
}

/// Two values match when both are NULL, or neither is NULL and they are equal: a number equals
/// the cell's number, whatever its type, and a text equals the cell's text.
fn value_matches(actual: &Cell, cell: Option<&str>) -> bool {
    match (actual, cell) {
        (Cell::Null, None) => true,
        (Cell::Exact { .. }, Some(text)) => exact_of_text(text).as_ref() == Some(actual),
        (Cell::Text(value), Some(text)) => value == text,
        _ => false,
    }
}

fn describe_expected(rows: &[Vec<Option<String>>]) -> String {
    let row = |cells: &Vec<Option<String>>| {
        let values: Vec<String> = cells
            .iter()
            .map(|cell| {
                cell.as_ref()
                    .map_or_else(|| "NULL".to_owned(), |text| format!("{text:?}"))
            })
            .collect();
        format!("({})", values.join(", "))
    };
    let rows: Vec<String> = rows.iter().map(row).collect();
    format!("[{}]", rows.join(", "))
}

#[cfg(test)]
mod tests {
    use duckdb::types::Decimal;
    use menura_contracts::types::common::{FloatBits, IntegerBits, LogicalType};
    use menura_contracts::types::compiled_plan::ColumnRole;

    use super::*;

    fn column(name: &str, logical_type: LogicalType) -> ResultColumn {
        ResultColumn {
            name: name.to_owned(),
            role: ColumnRole::Metric,
            logical_type,
            physical_type: String::new(),
            nullable: true,
            expression: None,
        }
    }

    fn schema() -> Vec<ResultColumn> {
        vec![
            column(
                "DEPTNO",
                LogicalType::Integer {
                    bits: IntegerBits::ThirtyTwo,
                    signed: true,
                },
            ),
            column(
                "avg_sal",
                LogicalType::Float {
                    bits: FloatBits::SixtyFour,
                },
            ),
        ]
    }

    fn expected(rows: &[[Option<&str>; 2]]) -> ExpectedTable {
        ExpectedTable {
            columns: vec!["deptno".to_owned(), "avg_sal".to_owned()],
            rows: rows
                .iter()
                .map(|row| row.iter().map(|cell| cell.map(str::to_owned)).collect())
                .collect(),
        }
    }

    #[test]
    fn cs_4_4_headers_match_case_insensitively_and_numbers_ignore_their_type() {
        let decimal = Decimal::new(10, 1, 100).unwrap();
        let actual = [vec![Value::Decimal(decimal), Value::Double(2.5)]];
        let wanted = expected(&[[Some("10"), Some("2.50")]]);
        let schema = [
            column(
                "deptno",
                LogicalType::Decimal {
                    precision: 10,
                    scale: 1,
                },
            ),
            schema()[1].clone(),
        ];
        assert_eq!(rows_mismatch(&schema, &actual, &wanted, false), None);
    }

    #[test]
    fn cs_4_4_approximate_numerics_match_once_rounded_to_2_places() {
        let actual = [vec![Value::Int(10), Value::Double(2_073.214_285_714_286)]];
        let wanted = expected(&[[Some("10"), Some("2073.21")]]);
        let far = expected(&[[Some("10"), Some("2073.214")]]);
        assert_eq!(rows_mismatch(&schema(), &actual, &wanted, false), None);
        assert!(rows_mismatch(&schema(), &actual, &far, false).is_some());
    }

    #[test]
    fn cs_4_4_rows_match_as_multisets_and_in_order_only_when_ordered() {
        let actual = [
            vec![Value::Int(20), Value::Null],
            vec![Value::Int(10), Value::Double(1.0)],
        ];
        let wanted = expected(&[[Some("10"), Some("1.00")], [Some("20"), None]]);
        assert_eq!(rows_mismatch(&schema(), &actual, &wanted, false), None);
        assert!(rows_mismatch(&schema(), &actual, &wanted, true).is_some());
    }

    #[test]
    fn cs_4_4_duplicates_count_and_null_matches_only_an_empty_cell() {
        let actual = [
            vec![Value::Int(10), Value::Null],
            vec![Value::Int(10), Value::Null],
        ];
        let once = expected(&[[Some("10"), None]]);
        let zero = expected(&[[Some("10"), Some("0")], [Some("10"), None]]);
        assert!(rows_mismatch(&schema(), &actual, &once, false).is_some());
        assert!(rows_mismatch(&schema(), &actual, &zero, false).is_some());
    }

    #[test]
    fn cs_4_4_a_text_matches_the_cell_text_exactly() {
        let schema = [column("name", LogicalType::Text)];
        let table = |text: &str| ExpectedTable {
            columns: vec!["name".to_owned()],
            rows: vec![vec![Some(text.to_owned())]],
        };
        let actual = [vec![Value::Text(String::new())]];
        assert_eq!(rows_mismatch(&schema, &actual, &table(""), false), None);
        assert!(rows_mismatch(&schema, &actual, &table(" "), false).is_some());
    }

    #[test]
    fn cs_4_4_different_headers_do_not_match() {
        let wanted = ExpectedTable {
            columns: vec!["deptno".to_owned(), "sum_sal".to_owned()],
            rows: Vec::new(),
        };
        assert!(rows_mismatch(&schema(), &[], &wanted, false).is_some());
    }
}

//! The expected result of an Apache Ossie case, read from the expected output of its command
//! (CS-4.4): a table, the code of an error, or any rejection. The value before it, the expansion,
//! is not normative and is ignored.

use crate::ossie::expected_json::{JsonResult, expected_json};
use crate::ossie::script_text::OutputPart;

/// An expected table: the column headers and, for each row, its cells. `None` is an empty cell,
/// which is NULL; `Some` is the text of the cell.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpectedTable {
    /// The headers, in column order.
    pub columns: Vec<String>,
    /// The rows; each has one cell per column.
    pub rows: Vec<Vec<Option<String>>>,
}

/// What a case expects.
#[derive(Debug, Clone, PartialEq)]
pub enum ExpectedResult {
    /// The query returns this table.
    Table(ExpectedTable),
    /// The query returns this result in the JSON result binding: an `executeJson` case
    /// (CS-4.4, "Expected JSON result").
    Json(JsonResult),
    /// Compilation fails with this first error code: an expected error of a Layer 3 case.
    Error(String),
    /// Compilation fails, whatever its error codes: an expected error of a Layer 2 case, whose
    /// text is not normative (CS-4.4, "Errors").
    Rejection,
}

/// How an expected error, `> error: <text>`, is read (CS-4.4, "Errors").
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ExpectedError {
    /// The text is `<code>: <message>`, and the case expects the first error code `<code>`.
    FirstCode,
    /// The text is not normative, and the case expects any rejection.
    AnyRejection,
    /// As [`Self::FirstCode`], and without an expected error, the case expects the JSON result
    /// of its raw string, not a table: an `executeJson` case.
    FirstCodeOrJson,
}

/// The expected result in `output`, an expected error read as `error_reading` says.
///
/// # Errors
///
/// Returns why `output` holds no single table or error: none, both, several, or a table whose
/// lines are not border, header, border, rows and border.
pub(crate) fn expected_result(
    output: &[OutputPart],
    error_reading: ExpectedError,
) -> Result<ExpectedResult, String> {
    let errors: Vec<&String> = output
        .iter()
        .filter_map(|part| match part {
            OutputPart::Error(message) => Some(message),
            _ => None,
        })
        .collect();
    let table_lines: Vec<&str> = output
        .iter()
        .filter_map(|part| match part {
            OutputPart::TableLine(line) => Some(line.as_str()),
            _ => None,
        })
        .collect();
    match (errors.as_slice(), table_lines.is_empty()) {
        ([message], true) => Ok(match error_reading {
            ExpectedError::FirstCode | ExpectedError::FirstCodeOrJson => {
                ExpectedResult::Error(error_code(message))
            }
            ExpectedError::AnyRejection => ExpectedResult::Rejection,
        }),
        ([], true) if error_reading == ExpectedError::FirstCodeOrJson => {
            expected_json(output).map(ExpectedResult::Json)
        }
        ([], false) if error_reading == ExpectedError::FirstCodeOrJson => {
            Err("an `executeJson` case expects a JSON result, not a table".to_owned())
        }
        ([], false) => parse_table(&table_lines).map(ExpectedResult::Table),
        ([], true) => Err("the case has no expected table or error".to_owned()),
        _ => Err("the case expects more than one table or error".to_owned()),
    }
}

/// The code of the error message `<code>: <message>`.
fn error_code(message: &str) -> String {
    message
        .split_once(':')
        .map_or(message, |(code, _)| code)
        .trim()
        .to_owned()
}

/// The table written by `lines`.
fn parse_table(lines: &[&str]) -> Result<ExpectedTable, String> {
    let is_border = |line: &&str| line.starts_with('+');
    let (Some(first), Some(last)) = (lines.first(), lines.last()) else {
        return Err("the table is empty".to_owned());
    };
    let well_formed = lines.len() >= 4
        && is_border(first)
        && is_border(last)
        && is_border(&lines[2])
        && lines[1..lines.len() - 1]
            .iter()
            .enumerate()
            .all(|(index, line)| index == 1 || line.starts_with('|'));
    if !well_formed {
        return Err("the table is not border, header, border, rows and border".to_owned());
    }
    let columns = table_cells(lines[1])?
        .into_iter()
        .map(Option::unwrap_or_default)
        .collect::<Vec<_>>();
    let rows = lines[3..lines.len() - 1]
        .iter()
        .map(|line| table_cells(line))
        .collect::<Result<Vec<_>, _>>()?;
    if rows.iter().any(|row| row.len() != columns.len()) {
        return Err("a row of the table has not one cell per column".to_owned());
    }
    Ok(ExpectedTable { columns, rows })
}

/// The cells of the table line `line`: separated by `|`, read without their padding spaces. An
/// empty cell is `None`; a cell that starts with `"` is a quoted string with the escapes of JSON.
pub(crate) fn table_cells(line: &str) -> Result<Vec<Option<String>>, String> {
    let mut rest = line
        .strip_prefix('|')
        .ok_or_else(|| format!("the table line `{line}` does not start with `|`"))?;
    let mut cells = Vec::new();
    while !rest.is_empty() {
        let trimmed = rest.trim_start_matches(' ');
        let (cell, after) = if trimmed.starts_with('"') {
            let (text, after) = quoted_cell(trimmed)?;
            (Some(text), after.trim_start_matches(' '))
        } else {
            let end = trimmed
                .find('|')
                .ok_or_else(|| format!("the table line `{line}` does not end with `|`"))?;
            let text = trimmed[..end].trim_end_matches(' ');
            ((!text.is_empty()).then(|| text.to_owned()), &trimmed[end..])
        };
        rest = after
            .strip_prefix('|')
            .ok_or_else(|| format!("a cell of the table line `{line}` is not closed by `|`"))?;
        cells.push(cell);
    }
    Ok(cells)
}

/// The quoted cell at the start of `text`, decoded with the escapes of JSON, and the text after
/// it.
fn quoted_cell(text: &str) -> Result<(String, &str), String> {
    let mut escaped = false;
    for (index, character) in text.char_indices().skip(1) {
        match character {
            _ if escaped => escaped = false,
            '\\' => escaped = true,
            '"' => {
                let quoted = &text[..=index];
                let value: String = serde_json::from_str(quoted)
                    .map_err(|error| format!("the quoted cell {quoted} is invalid: {error}"))?;
                return Ok((value, &text[index + 1..]));
            }
            _ => {}
        }
    }
    Err(format!("the quoted cell {text} is not closed"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(text: &str) -> Vec<OutputPart> {
        text.lines()
            .map(|line| OutputPart::TableLine(line.to_owned()))
            .collect()
    }

    #[test]
    fn cs_4_4_reads_the_expected_table_after_the_expansion() {
        let mut output = vec![OutputPart::Value("{_|\nSELECT 1\n|_} : string".to_owned())];
        output.extend(lines(
            "+--------+-----+\n| region | n   |\n+--------+-----+\n| NORTH  |     |\n|   WEST | 300 |\n+--------+-----+",
        ));
        assert_eq!(
            expected_result(&output, ExpectedError::FirstCode),
            Ok(ExpectedResult::Table(ExpectedTable {
                columns: vec!["region".to_owned(), "n".to_owned()],
                rows: vec![
                    vec![Some("NORTH".to_owned()), None],
                    vec![Some("WEST".to_owned()), Some("300".to_owned())],
                ],
            }))
        );
    }

    #[test]
    fn cs_4_4_a_quoted_cell_is_literal_text() {
        assert_eq!(
            table_cells("| \"\" | \"a|b\" | \" x\\n\" |"),
            Ok(vec![
                Some(String::new()),
                Some("a|b".to_owned()),
                Some(" x\n".to_owned())
            ])
        );
    }

    #[test]
    fn cs_4_4_an_expected_error_keeps_only_its_code() {
        let output = [OutputPart::Error(
            "E_AMBIGUOUS_PATH: 2 paths lead from store_sales to date_dim".to_owned(),
        )];
        assert_eq!(
            expected_result(&output, ExpectedError::FirstCode),
            Ok(ExpectedResult::Error("E_AMBIGUOUS_PATH".to_owned()))
        );
    }

    #[test]
    fn cs_4_4_a_layer_2_expected_error_is_any_rejection_whatever_its_text() {
        let output = [OutputPart::Error("cannot evaluate AGG(sum_sal)".to_owned())];
        assert_eq!(
            expected_result(&output, ExpectedError::AnyRejection),
            Ok(ExpectedResult::Rejection)
        );
    }

    #[test]
    fn cs_4_4_a_case_needs_exactly_one_table_or_error() {
        assert!(expected_result(&[], ExpectedError::FirstCode).is_err());
        let mut both = lines("+---+\n| a |\n+---+\n+---+");
        both.push(OutputPart::Error("E_X: y".to_owned()));
        assert!(expected_result(&both, ExpectedError::FirstCode).is_err());
        assert!(
            expected_result(
                &lines("+---+\n| a |\n| 1 |\n+---+"),
                ExpectedError::FirstCode
            )
            .is_err()
        );
        assert!(
            expected_result(
                &lines("+---+\n| a |\n+---+\n| 1 | 2 |\n+---+"),
                ExpectedError::FirstCode
            )
            .is_err()
        );
    }
}

//! The line and column of a JSON parse error in the text, as PLN-5.5 writes them: both count
//! from 1, columns in Unicode code points, and an error at the end of the text is placed just
//! after its last character.
//!
//! `serde_json` counts columns in bytes, places an error at the end of the text on its last
//! character, and writes column 0 at the start of a line; this module converts its position.

use serde_json::error::Category;

/// The position of `error`, raised while parsing `text`, as `(line, column)` (PLN-5.5).
pub(crate) fn json_error_position(text: &str, error: &serde_json::Error) -> (u64, u64) {
    if error.classify() == Category::Eof {
        return end_position(text);
    }
    let line = error.line().max(1);
    match error.column() {
        // Column 0 is the line feed that ends the line before.
        0 => end_of_line(text, line.saturating_sub(1).max(1)),
        byte_column => (
            count(line),
            code_point_column(line_text(text, line), byte_column),
        ),
    }
}

/// The message of `error` with the position of PLN-5.5 in place of the one `serde_json` writes.
pub(crate) fn json_error_message(error: &serde_json::Error, (line, column): (u64, u64)) -> String {
    let message = error.to_string();
    let written = format!(" at line {} column {}", error.line(), error.column());
    let without = message.strip_suffix(&written).unwrap_or(&message);
    format!("{without} at line {line} column {column}")
}

/// The position just after the last character of `text`.
fn end_position(text: &str) -> (u64, u64) {
    let last_line = text.rsplit('\n').next().unwrap_or("");
    (
        count(text.matches('\n').count().saturating_add(1)),
        count(last_line.chars().count().saturating_add(1)),
    )
}

/// The position of the line feed that ends line `line`, counted from 1.
fn end_of_line(text: &str, line: usize) -> (u64, u64) {
    (
        count(line),
        count(line_text(text, line).chars().count().saturating_add(1)),
    )
}

/// The text of line `line`, counted from 1, without its line feed.
fn line_text(text: &str, line: usize) -> &str {
    text.split('\n').nth(line.saturating_sub(1)).unwrap_or("")
}

/// The column, in code points, of the character that holds byte `byte_column` (counted from 1)
/// of `line`.
fn code_point_column(line: &str, byte_column: usize) -> u64 {
    let characters = line
        .char_indices()
        .take_while(|(start, _)| *start < byte_column)
        .count();
    count(characters.max(1))
}

fn count(value: usize) -> u64 {
    u64::try_from(value).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::{json_error_message, json_error_position};

    fn position(text: &str) -> (u64, u64) {
        let error = serde_json::from_str::<serde_json::Value>(text).unwrap_err();
        json_error_position(text, &error)
    }

    #[test]
    fn pln_5_5_after_a_final_line_feed_is_column_1_of_the_next_line() {
        assert_eq!(position("{\n"), (2, 1));
        assert_eq!(position("{\n\n"), (3, 1));
        assert_eq!(position("\n"), (2, 1));
    }

    #[test]
    fn pln_5_5_the_end_of_the_text_is_just_after_its_last_character() {
        assert_eq!(position(""), (1, 1));
        assert_eq!(position("{"), (1, 2));
        assert_eq!(position("[1,"), (1, 4));
        assert_eq!(position("[\n  1,"), (2, 5));
    }

    #[test]
    fn pln_5_5_columns_count_code_points() {
        assert_eq!(position("\"é"), (1, 3));
        assert_eq!(position("{\"é\": x}"), (1, 7));
        assert_eq!(position("é"), (1, 1));
    }

    #[test]
    fn pln_5_5_an_error_inside_the_text_is_on_its_character() {
        assert_eq!(position("{\"a\":1}x"), (1, 8));
        assert_eq!(position("{\"a\":1}\n x"), (2, 2));
        assert_eq!(position("[1]\r\n,"), (2, 1));
    }

    #[test]
    fn pln_5_5_a_line_feed_in_a_string_is_at_the_end_of_its_line() {
        let text = "{\"a\": \"x\ny\"}";
        let error = serde_json::from_str::<serde_json::Value>(text).unwrap_err();
        assert_eq!(error.column(), 0, "{error}");
        assert_eq!(json_error_position(text, &error), (1, 9));
    }

    #[test]
    fn pln_5_5_column_0_is_never_written() {
        for text in ["", "\n", "{\n", "{\"a\": \"x\ny\"}", "[1,\n\n", "\n\n x"] {
            let (line, column) = position(text);
            assert!(line.min(column) >= 1, "{text:?}: {line}:{column}");
        }
    }

    #[test]
    fn pln_5_5_the_message_writes_the_same_position() {
        let text = "{\n";
        let error = serde_json::from_str::<serde_json::Value>(text).unwrap_err();
        let message = json_error_message(&error, json_error_position(text, &error));
        assert_eq!(message, "EOF while parsing an object at line 2 column 1");
    }
}

//! `E_INVALID_QUERY` for an `alias` that contains a control character (E1-2.2): no engine can
//! be handed such a name.

use serde_json::Value;

use crate::error::{ParseError, ParseErrorCode};
use crate::pointer::{DIMENSIONS, METRICS, item};

/// Checks the `alias` of every dimension and metric item of the wide-table form, in document
/// order, after the JSON Schema accepted the document (E2-5 row 1).
///
/// # Errors
///
/// `E_INVALID_QUERY` at the first `alias` that contains U+0000 to U+001F or U+007F.
pub(crate) fn check_aliases(document: &Value) -> Result<(), ParseError> {
    for (array, member) in [(DIMENSIONS, "dimensions"), (METRICS, "metrics")] {
        let items = document
            .get("query")
            .and_then(|query| query.get(member))
            .and_then(Value::as_array);
        for (index, entry) in items.into_iter().flatten().enumerate() {
            let alias = entry.get("alias").and_then(Value::as_str);
            if alias.is_some_and(has_control_character) {
                return Err(ParseError::new(
                    ParseErrorCode::InvalidQuery,
                    &format!("{}/alias", item(array, index)),
                    "the alias contains a control character (U+0000 to U+001F, or U+007F), \
                     which no output name may contain"
                        .to_owned(),
                ));
            }
        }
    }
    Ok(())
}

/// Whether `text` contains a control character: U+0000 to U+001F, or U+007F.
pub(crate) fn has_control_character(text: &str) -> bool {
    text.chars()
        .any(|character| character <= '\u{1F}' || character == '\u{7F}')
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::{check_aliases, has_control_character};

    #[test]
    fn e1_2_2_control_characters() {
        for text in ["a\u{0}", "\u{1F}", "a\u{7F}b", "\t"] {
            assert!(has_control_character(text), "{text:?}");
        }
        for text in ["sale count", "\u{80}", "é", ""] {
            assert!(!has_control_character(text), "{text:?}");
        }
    }

    #[test]
    fn e1_2_2_the_first_alias_with_a_control_character_is_located() {
        let document = json!({"query": {
            "dimensions": ["sales.region", {"field": "sales.channel", "alias": "a\u{1}"}],
            "metrics": [{"metric": "sale_count", "alias": "b\u{0}"}]
        }});
        let error = check_aliases(&document).expect_err("the alias is rejected");
        assert_eq!(error.code, crate::ParseErrorCode::InvalidQuery);
        assert_eq!(error.pointer, "/query/dimensions/1/alias");
        let valid = json!({"query": {"metrics": [{"metric": "m", "alias": "total"}]}});
        assert!(check_aliases(&valid).is_ok());
    }
}

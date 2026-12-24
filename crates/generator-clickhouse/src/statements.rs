//! The statement pieces of [`ClickHouse`]: select items named explicitly, the `SETTINGS`
//! clause, `throwIf`, the orderings of E6-7.14 and E6-7.15, null-safe equalities (E6-7.4),
//! the aggregates the steps add, and the shapes `ClickHouse` cannot join or union on (E6-7).

use menura_contracts::types::common::LogicalType;
use menura_contracts::types::query::RankMethod;
use menura_generator::{AdditivityCondition, DialectStatements, GenerateError};
use menura_model::internal_model::NormalizedName;

use crate::dialect::ClickHouse;
use crate::messages::error_message;
use crate::null_safe::join_equal;
use crate::ordering::{partition_terms, sort_terms, window_sort_terms};
use crate::raise::raise;
use crate::settings::SETTINGS;
use crate::types::physical_type;

/// The indentation of one level of the statement text (E6-4.9).
const INDENT: &str = "  ";

impl DialectStatements for ClickHouse {
    fn select_item(&self, item: &str) -> String {
        named_item(item)
    }

    /// The `SETTINGS` clause, one setting per line (E6-7.8, E6-4.9).
    fn statement_end(&self) -> Vec<String> {
        let mut lines = vec!["SETTINGS".to_owned()];
        let final_setting = SETTINGS.len().saturating_sub(1);
        for (index, setting) in SETTINGS.iter().enumerate() {
            let separator = if index == final_setting { "" } else { "," };
            lines.push(format!("{INDENT}{setting}{separator}"));
        }
        lines
    }

    fn raise(&self, condition: &str, message: &str) -> String {
        raise(condition, message)
    }

    /// `nullIf(throwIf(…) + …, 0)`: `throwIf` takes a constant message, so each condition is
    /// raised when it is the first (E6-7.5).
    fn raise_first_condition(&self, first: &str, metric: &NormalizedName) -> String {
        let raised: Vec<String> = AdditivityCondition::ALL
            .iter()
            .map(|condition| {
                let met = format!("{first} = {}", condition.message_sql(self, metric));
                condition.raise_sql(self, metric, &met)
            })
            .collect();
        format!("nullIf({}, 0)", raised.join(" + "))
    }

    fn error_message(&self, error: &GenerateError) -> Option<String> {
        error_message(error)
    }

    fn sort_terms(
        &self,
        column: &str,
        logical_type: &LogicalType,
        direction: &str,
        nulls: &str,
    ) -> String {
        sort_terms(column, logical_type, direction, nulls)
    }

    fn window_sort_terms(
        &self,
        column: &str,
        logical_type: &LogicalType,
        direction: &str,
        nulls: &str,
    ) -> String {
        window_sort_terms(column, logical_type, direction, nulls)
    }

    fn partition_terms(&self, column: &str, logical_type: &LogicalType) -> String {
        partition_terms(column, logical_type)
    }

    /// `rank()` and `dense_rank()` return an unsigned integer (E6-7.9).
    fn rank_function(&self, method: RankMethod) -> &'static str {
        match method {
            RankMethod::Rank => "rank()",
            RankMethod::DenseRank => "dense_rank()",
        }
    }

    /// `accurateCast`, which raises an error rather than wrap a value that does not fit
    /// (E6-7.9).
    fn rank_cast(&self, value: &str, logical_type: &LogicalType) -> Option<String> {
        physical_type(logical_type).map(|physical| format!("accurateCast({value}, '{physical}')"))
    }

    fn join_not_distinct(&self, left: &str, right: &str) -> String {
        join_equal(left, right)
    }

    fn signed_row_count(&self) -> String {
        "CAST(coalesce(count(), 0) AS Int64)".to_owned()
    }

    fn count_rows(&self) -> String {
        "coalesce(count(), 0)".to_owned()
    }

    fn count_all(&self) -> String {
        "count()".to_owned()
    }

    fn minimum(&self, value: &str) -> String {
        format!("min({value})")
    }

    fn minimum_or_null(&self, value: &str) -> String {
        format!("minOrNull({value})")
    }

    fn maximum_or_null(&self, value: &str) -> String {
        format!("maxOrNull({value})")
    }

    /// `DISTINCT` is written, whatever `union_default_mode` holds.
    fn union_distinct(&self) -> &'static str {
        "UNION DISTINCT"
    }

    /// `"menura_name"`: no dot, which `ClickHouse` reads as a path in a name (E6-7.1).
    fn synthesized_column(&self, name: &str) -> String {
        format!("\"menura_{name}\"")
    }

    fn joins_on_any_condition(&self) -> bool {
        false
    }

    fn keeps_names_through_star(&self) -> bool {
        false
    }

    fn casts_union_branches(&self) -> bool {
        true
    }
}

/// `item`, named explicitly when it is a qualified column `"alias"."column"` and nothing else:
/// `"alias"."column" AS "column"`. `ClickHouse` may name such an item `alias.column` across a
/// join, so a step that reads it by `"column"` would not find it; an explicit name keeps the
/// output names of every step independent of that naming (E6-7.1).
fn named_item(item: &str) -> String {
    match qualified_column(item) {
        Some(column) => format!("{item} AS {column}"),
        None => item.to_owned(),
    }
}

/// The quoted column of `item` when `item` is exactly `"alias"."column"`.
fn qualified_column(item: &str) -> Option<&str> {
    let (_, rest) = quoted_prefix(item)?;
    let column = rest.strip_prefix('.')?;
    let (column_length, rest) = quoted_prefix(column)?;
    rest.is_empty().then_some(&column[..column_length])
}

/// The length of the quoted identifier that starts `text`, every inner double quote doubled
/// (E6-7.1), and the text after it.
fn quoted_prefix(text: &str) -> Option<(usize, &str)> {
    let body = text.strip_prefix('"')?;
    let mut characters = body.char_indices().peekable();
    while let Some((index, character)) = characters.next() {
        if character != '"' {
            continue;
        }
        if characters.next_if(|(_, next)| *next == '"').is_none() {
            let length = index + 2;
            return Some((length, &text[length..]));
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use menura_generator::DialectStatements;

    use super::named_item;
    use crate::dialect::ClickHouse;

    #[test]
    fn e6_7_1_a_qualified_column_is_selected_under_its_own_name() {
        assert_eq!(
            named_item("\"menura_fill\".\"entity_1\""),
            "\"menura_fill\".\"entity_1\" AS \"entity_1\""
        );
        assert_eq!(
            named_item("\"a\"\"b\".\"c.\"\"d\""),
            "\"a\"\"b\".\"c.\"\"d\" AS \"c.\"\"d\""
        );
    }

    #[test]
    fn e6_7_1_other_items_keep_their_text() {
        for item in [
            "\"entity_1\"",
            "\"menura_fill\".\"entity_1\" AS \"entity_1\"",
            "\"menura_value\".\"x\" = \"menura_expected\".\"y\"",
            "NULL AS \"entity_1\"",
            "max(\"a\".\"b\")",
            "\"a\".\"b\".\"c\"",
        ] {
            assert_eq!(named_item(item), item);
        }
    }

    #[test]
    fn e6_7_8_the_statement_ends_with_every_setting() {
        let end = ClickHouse.statement_end();
        assert_eq!(end.first().map(String::as_str), Some("SETTINGS"));
        assert_eq!(end.len(), 10);
        assert_eq!(
            end.last().map(String::as_str),
            Some("  use_variant_as_common_type = 0")
        );
    }
}

//! The statement pieces of [`ClickHouse`]: column items named explicitly, the `SETTINGS`
//! clause, `throwIf`, the orderings of E6-7.14 and E6-7.15, null-safe equalities (E6-7.4),
//! the aggregates the steps add, and the shapes `ClickHouse` cannot join or union on (E6-7).

use menura_contracts::types::common::LogicalType;
use menura_contracts::types::query::RankMethod;
use menura_generator::{AdditivityCondition, DialectStatements, GenerateError};
use menura_model::internal_model::NormalizedName;
use menura_representations::logical_plan::WindowFunction;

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
    /// `"relation"."column" AS "column"`: `ClickHouse` may name a qualified column
    /// `relation.column` across a join, so a step that reads it by `"column"` would not find
    /// it; an explicit name keeps the output names of every step independent of that naming
    /// (E6-7.1).
    fn select_column(&self, relation: &str, column: &str) -> String {
        format!("{relation}.{column} AS {column}")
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

    fn window_call(
        &self,
        function: WindowFunction,
        arguments: &[String],
        count: Option<&str>,
    ) -> String {
        window_call(function, arguments, count.unwrap_or_default())
    }

    /// `lagInFrame` and `leadInFrame` read the rows of their frame only: the whole partition
    /// makes them `LAG` and `LEAD` (SQN-6.1), which take no frame of their own (SQN-6.3).
    fn window_frame(&self, function: WindowFunction, frame: Option<String>) -> Option<String> {
        match function {
            WindowFunction::Lag(_) | WindowFunction::Lead(_) => {
                Some("ROWS BETWEEN UNBOUNDED PRECEDING AND UNBOUNDED FOLLOWING".to_owned())
            }
            _ => frame,
        }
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

/// The call of `function` with `arguments` in this dialect (SQN-6.1): `first_value` and
/// `last_value` that read NULL as a value, as standard SQL does, and `lagInFrame` and
/// `leadInFrame` for `LAG` and `LEAD`.
fn window_call(function: WindowFunction, arguments: &[String], count: &str) -> String {
    let joined = arguments.join(", ");
    match function {
        WindowFunction::RowNumber => "row_number()".to_owned(),
        WindowFunction::Rank => "rank()".to_owned(),
        WindowFunction::DenseRank => "dense_rank()".to_owned(),
        WindowFunction::Ntile(_) => format!("ntile({count})"),
        WindowFunction::PercentRank => "percent_rank()".to_owned(),
        WindowFunction::CumeDist => "cume_dist()".to_owned(),
        WindowFunction::Lag(_) => offset_call("lagInFrame", count, arguments),
        WindowFunction::Lead(_) => offset_call("leadInFrame", count, arguments),
        WindowFunction::FirstValue => format!("first_value_respect_nulls({joined})"),
        WindowFunction::LastValue => format!("last_value_respect_nulls({joined})"),
        WindowFunction::NthValue(_) => format!("nth_value({joined}, {count})"),
        WindowFunction::Sum => format!("sum({joined})"),
        WindowFunction::Count => format!("count({joined})"),
        WindowFunction::CountRows => "count()".to_owned(),
        WindowFunction::Avg => format!("avg({joined})"),
        WindowFunction::Min => format!("min({joined})"),
        WindowFunction::Max => format!("max({joined})"),
    }
}

/// `lagInFrame` or `leadInFrame`, named `name`, of the first of `arguments` by `offset`, with
/// the second of `arguments` as its default when there is one.
fn offset_call(name: &str, offset: &str, arguments: &[String]) -> String {
    let mut parts: Vec<String> = arguments.iter().take(1).cloned().collect();
    parts.push(offset.to_owned());
    parts.extend(arguments.iter().skip(1).cloned());
    format!("{name}({})", parts.join(", "))
}

#[cfg(test)]
mod tests {
    use menura_generator::DialectStatements;

    use crate::dialect::ClickHouse;

    #[test]
    fn e6_7_1_a_column_item_is_selected_under_its_own_name() {
        assert_eq!(
            ClickHouse.select_column("\"menura_fill\"", "\"entity_1\""),
            "\"menura_fill\".\"entity_1\" AS \"entity_1\""
        );
        assert_eq!(
            ClickHouse.select_column("\"a\"\"b\"", "\"c.\"\"d\""),
            "\"a\"\"b\".\"c.\"\"d\" AS \"c.\"\"d\""
        );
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

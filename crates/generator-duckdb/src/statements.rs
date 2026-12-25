//! The statement pieces of [`DuckDb`]: raised errors, orderings, null-safe equalities, the
//! aggregates the steps add and the shapes `DuckDB` joins and unions on (E6-4, E6-5).

use menura_contracts::types::common::LogicalType;
use menura_contracts::types::query::RankMethod;
use menura_generator::{DialectStatements, GenerateError};
use menura_model::internal_model::NormalizedName;
use menura_representations::logical_plan::WindowFunction;

use crate::dialect::DuckDb;
use crate::types::physical_type;
use crate::values::text_sql;

impl DialectStatements for DuckDb {
    /// `error('message')`: the runtime error, raised only on the rows that compute it, so the
    /// condition is the caller's `CASE` (E6-4.6a, E6-4.6b).
    fn raise(&self, _condition: &str, message: &str) -> String {
        format!("error({})", text_sql(message))
    }

    /// `error(first)`: the least violation text is the message itself (E6-4.6b).
    fn raise_first_condition(&self, first: &str, _metric: &NormalizedName) -> String {
        format!("error({first})")
    }

    fn error_message(&self, _error: &GenerateError) -> Option<String> {
        None
    }

    fn sort_terms(
        &self,
        column: &str,
        _logical_type: &LogicalType,
        direction: &str,
        nulls: &str,
    ) -> String {
        format!("{column} {direction} {nulls}")
    }

    fn window_sort_terms(
        &self,
        column: &str,
        logical_type: &LogicalType,
        direction: &str,
        nulls: &str,
    ) -> String {
        self.sort_terms(column, logical_type, direction, nulls)
    }

    fn partition_terms(&self, column: &str, _logical_type: &LogicalType) -> String {
        column.to_owned()
    }

    fn rank_function(&self, method: RankMethod) -> &'static str {
        match method {
            RankMethod::Rank => "RANK()",
            RankMethod::DenseRank => "DENSE_RANK()",
        }
    }

    fn window_call(
        &self,
        function: WindowFunction,
        arguments: &[String],
        count: Option<&str>,
    ) -> String {
        window_call(function, arguments, count.unwrap_or_default())
    }

    fn rank_cast(&self, value: &str, logical_type: &LogicalType) -> Option<String> {
        physical_type(logical_type).map(|physical| format!("CAST({value} AS {physical})"))
    }

    fn join_not_distinct(&self, left: &str, right: &str) -> String {
        format!("{left} IS NOT DISTINCT FROM {right}")
    }

    fn signed_row_count(&self) -> String {
        "CAST(COUNT(*) AS BIGINT)".to_owned()
    }

    fn count_rows(&self) -> String {
        "COUNT(*)".to_owned()
    }

    fn count_all(&self) -> String {
        "COUNT(*)".to_owned()
    }

    fn minimum(&self, value: &str) -> String {
        format!("MIN({value})")
    }

    fn minimum_or_null(&self, value: &str) -> String {
        self.minimum(value)
    }

    fn maximum_or_null(&self, value: &str) -> String {
        format!("MAX({value})")
    }

    fn union_distinct(&self) -> &'static str {
        "UNION"
    }

    fn synthesized_column(&self, name: &str) -> String {
        format!("\"menura.{name}\"")
    }

    fn joins_on_any_condition(&self) -> bool {
        true
    }

    fn keeps_names_through_star(&self) -> bool {
        true
    }

    fn casts_union_branches(&self) -> bool {
        false
    }
}

/// The call of `function` with `arguments`, written as standard SQL writes it (SQN-6.1).
fn window_call(function: WindowFunction, arguments: &[String], count: &str) -> String {
    let joined = arguments.join(", ");
    match function {
        WindowFunction::RowNumber => "ROW_NUMBER()".to_owned(),
        WindowFunction::Rank => "RANK()".to_owned(),
        WindowFunction::DenseRank => "DENSE_RANK()".to_owned(),
        WindowFunction::Ntile(_) => format!("NTILE({count})"),
        WindowFunction::PercentRank => "PERCENT_RANK()".to_owned(),
        WindowFunction::CumeDist => "CUME_DIST()".to_owned(),
        WindowFunction::Lag(_) => offset_call("LAG", count, arguments),
        WindowFunction::Lead(_) => offset_call("LEAD", count, arguments),
        WindowFunction::FirstValue => format!("FIRST_VALUE({joined})"),
        WindowFunction::LastValue => format!("LAST_VALUE({joined})"),
        WindowFunction::NthValue(_) => format!("NTH_VALUE({joined}, {count})"),
        WindowFunction::Sum => format!("SUM({joined})"),
        WindowFunction::Count => format!("COUNT({joined})"),
        WindowFunction::CountRows => "COUNT(*)".to_owned(),
        WindowFunction::Avg => format!("AVG({joined})"),
        WindowFunction::Min => format!("MIN({joined})"),
        WindowFunction::Max => format!("MAX({joined})"),
    }
}

/// `LAG` or `LEAD`, named `name`, of the first of `arguments` by `offset`, with the second of
/// `arguments` as its default when there is one.
fn offset_call(name: &str, offset: &str, arguments: &[String]) -> String {
    let mut parts: Vec<String> = arguments.iter().take(1).cloned().collect();
    parts.push(offset.to_owned());
    parts.extend(arguments.iter().skip(1).cloned());
    format!("{name}({})", parts.join(", "))
}

#[cfg(test)]
mod tests {
    use menura_contracts::types::common::LogicalType;
    use menura_contracts::types::query::RankMethod;
    use menura_generator::{AdditivityCondition, DialectStatements};
    use menura_model::internal_model::NormalizedName;

    use crate::dialect::DuckDb;

    fn raised(condition: AdditivityCondition, metric: &str) -> String {
        condition.raise_sql(&DuckDb, &NormalizedName::new(metric), "TRUE")
    }

    #[test]
    fn e6_4_9_a_column_item_keeps_the_name_duckdb_gives_it() {
        assert_eq!(
            DuckDb.select_column("\"menura_row\"", "\"ORDER_ID\""),
            "\"menura_row\".\"ORDER_ID\""
        );
    }

    #[test]
    fn radd_01_missing_entity_names_the_metric() {
        assert_eq!(
            raised(AdditivityCondition::MissingEntity, "BALANCE"),
            "error('RADD-01: missing: error and an expected entity has no row in metric BALANCE')"
        );
    }

    #[test]
    fn radd_02_unexpected_row_names_the_metric() {
        assert_eq!(
            raised(AdditivityCondition::UnexpectedRow, "BALANCE"),
            "error('RADD-02: unexpected: error and an unexpected row exists in metric BALANCE')"
        );
    }

    #[test]
    fn radd_03_null_value_names_the_metric() {
        assert_eq!(
            raised(AdditivityCondition::NullValue, "BALANCE"),
            "error('RADD-03: nulls: error and a NULL value exists in metric BALANCE')"
        );
    }

    #[test]
    fn radd_04_stale_value_names_the_metric() {
        assert_eq!(
            raised(AdditivityCondition::StaleValue, "BALANCE"),
            "error('RADD-04: on_stale: error and a carried value is too old in metric BALANCE')"
        );
    }

    #[test]
    fn e6_4_11_the_message_is_a_quoted_literal() {
        assert_eq!(
            raised(AdditivityCondition::NullValue, "O'BRIEN STOCK"),
            "error('RADD-03: nulls: error and a NULL value exists in metric O''BRIEN STOCK')"
        );
    }

    #[test]
    fn rnk_7_1_window_writes_explicit_null_order() {
        assert_eq!(DuckDb.rank_function(RankMethod::DenseRank), "DENSE_RANK()");
        assert_eq!(DuckDb.rank_function(RankMethod::Rank), "RANK()");
        assert_eq!(
            DuckDb.window_sort_terms("\"revenue\"", &LogicalType::Text, "DESC", "NULLS LAST"),
            "\"revenue\" DESC NULLS LAST"
        );
        assert_eq!(
            DuckDb.partition_terms("\"region\"", &LogicalType::Text),
            "\"region\""
        );
    }
}

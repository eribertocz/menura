//! [`ClickHouse`], the `ClickHouse` dialect (E6-7): its type names, casts, placeholders,
//! constants and the checks of what it cannot express. Its statement pieces, calendar and
//! expressions are in their own files.

use menura_contracts::types::catalog::CatalogSchemaDocument;
use menura_contracts::types::common::LogicalType;
use menura_generator::{DialectChecks, DialectTypes, DialectValues, GenerateError, date_text};
use menura_model::expression::Literal;
use menura_model::internal_model::{InternalModel, NormalizedName, OpenEnd};
use menura_representations::bound_query::BoundQuery;
use menura_representations::logical_plan::{OutputSchema, PlanNode, PopulationRule};
use serde_json::Value;

use crate::equal_names::check_equal_names;
use crate::expressible;
use crate::types::{cast_sql, column_type, digits, is_inexpressible, nullable_type, physical_type};
use crate::values::{literal_sql, text_sql};

/// The `ClickHouse` dialect of the generator (E6-7).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ClickHouse;

impl DialectTypes for ClickHouse {
    fn type_name(&self, logical_type: &LogicalType) -> Option<String> {
        physical_type(logical_type)
    }

    fn column_type_name(&self, logical_type: &LogicalType, nullable: bool) -> Option<String> {
        column_type(logical_type, nullable)
    }

    fn nullable_type_name(&self, logical_type: &LogicalType) -> Option<String> {
        nullable_type(logical_type)
    }

    fn cast(&self, value: &str, logical_type: &LogicalType) -> Option<String> {
        cast_sql(value, logical_type)
    }

    /// A NULL value is bound as the `Nullable` type, any other as the plain one (E6-7.3).
    fn parameter_type(&self, logical_type: &LogicalType, value: &Value) -> Option<String> {
        if value.is_null() {
            nullable_type(logical_type)
        } else {
            physical_type(logical_type)
        }
    }

    fn text_type(&self) -> String {
        "String".to_owned()
    }

    fn date_type(&self) -> String {
        "Date32".to_owned()
    }

    /// `{pn:type}`: the `ClickHouse` name of the parameter's logical type at every use, so
    /// that the SQL never depends on how an executor binds the value (E6-7.3, E6-4.10).
    fn placeholder(&self, position: u64, type_name: &str) -> String {
        format!("{{p{position}:{type_name}}}")
    }

    fn is_inexpressible(&self, logical_type: &LogicalType) -> bool {
        is_inexpressible(logical_type)
    }
}

impl DialectValues for ClickHouse {
    fn literal(&self, literal: &Literal) -> Option<String> {
        literal_sql(literal)
    }

    fn text_literal(&self, text: &str) -> String {
        text_sql(text)
    }

    /// A `Date32` for a `date`, a UTC `DateTime64` of the column's precision for a
    /// `timestamp with time zone`; `None` for any other pair (VAL-1.2, E6-7.12).
    fn open_end_constant(&self, open_end: &OpenEnd, logical_type: &LogicalType) -> Option<String> {
        match (open_end, logical_type) {
            (OpenEnd::Date(date), LogicalType::Date) => {
                Some(format!("toDate32({})", text_sql(&date_text(*date))))
            }
            (
                OpenEnd::Timestamp(timestamp),
                LogicalType::Timestamp {
                    precision,
                    with_time_zone: true,
                },
            ) if timestamp.with_time_zone => Some(format!(
                "toDateTime64({}, {}, 'UTC')",
                text_sql(&format!("{} {}", date_text(timestamp.date), timestamp.time)),
                digits(*precision)
            )),
            _ => None,
        }
    }

    fn null_if(&self, value: &str, constant: &str) -> String {
        format!("nullIf({value}, {constant})")
    }

    fn zero_if_null(&self, value: &str) -> String {
        format!("coalesce({value}, 0)")
    }
}

impl DialectChecks for ClickHouse {
    /// A relation `source` of three or more parts (E6-7.1), then a value `ClickHouse` cannot
    /// express (E6-7.12) or an outer join it cannot join on (SQJ-8.2).
    fn check_query(
        &self,
        plan: &PlanNode,
        query: &BoundQuery,
        model: &InternalModel,
        catalog: &CatalogSchemaDocument,
    ) -> Result<(), GenerateError> {
        expressible::check_query(plan, query, model, catalog)
    }

    /// Two equal output names (E6-7.17).
    fn check_result(&self, query: &BoundQuery) -> Result<(), GenerateError> {
        check_equal_names(query)
    }

    fn check_model_plans(
        &self,
        plans: &[&PlanNode],
        model: &InternalModel,
        catalog: &CatalogSchemaDocument,
    ) -> Result<(), GenerateError> {
        expressible::check_model_plans(plans, model, catalog)
    }

    fn check_open_end(
        &self,
        open_end: Option<&OpenEnd>,
        logical_type: Option<&LogicalType>,
        dataset: &NormalizedName,
        model: &InternalModel,
    ) -> Result<(), GenerateError> {
        expressible::check_open_end(open_end, logical_type, dataset, model)
    }

    fn check_rule_open_end(
        &self,
        rule: &PopulationRule,
        rows: &OutputSchema,
        dataset: &NormalizedName,
        model: &InternalModel,
    ) -> Result<(), GenerateError> {
        expressible::check_rule_open_end(rule, rows, dataset, model)
    }
}

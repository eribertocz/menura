//! The type names, casts and placeholders of a dialect (E6-4.2, E6-4.5).

use menura_contracts::types::common::LogicalType;
use serde_json::Value;

/// How a dialect names the logical types and casts a value to one.
pub trait DialectTypes {
    /// The dialect name of `logical_type`, or `None` when the dialect has no type for it.
    fn type_name(&self, logical_type: &LogicalType) -> Option<String>;

    /// The name of the type of a result column of `logical_type` (E6-4.5), nullable or not;
    /// `None` when the dialect has no type for it.
    fn column_type_name(&self, logical_type: &LogicalType, nullable: bool) -> Option<String>;

    /// The name of the type of `logical_type` that also holds NULL; `None` when the dialect
    /// has no type for it.
    fn nullable_type_name(&self, logical_type: &LogicalType) -> Option<String>;

    /// `value` cast to `logical_type`; `None` when the dialect has no type for it.
    fn cast(&self, value: &str, logical_type: &LogicalType) -> Option<String>;

    /// The type of the parameter that carries `value` as a `logical_type` (E6-4.2); `None`
    /// when the dialect has no type for it.
    fn parameter_type(&self, logical_type: &LogicalType, value: &Value) -> Option<String>;

    /// The name of the text type, the type of the text slots (E6-4.2).
    fn text_type(&self) -> String;

    /// The name of the date type, the type of the bound dates (E6-4.2a).
    fn date_type(&self) -> String;

    /// The placeholder of the parameter at `position` (counted from 1), read as `type_name`
    /// (E6-4.2).
    fn placeholder(&self, position: u64, type_name: &str) -> String;

    /// Whether `logical_type` is a type the dialect cannot express (E6-7.12), so that a
    /// value of it is a stop rather than a broken contract.
    fn is_inexpressible(&self, logical_type: &LogicalType) -> bool;
}

//! The constants of a dialect (E6-4.11).

use menura_contracts::types::common::LogicalType;
use menura_model::expression::Literal;
use menura_model::internal_model::OpenEnd;

/// How a dialect writes constants and the functions over them that the steps use.
pub trait DialectValues {
    /// The SQL text of the model constant `literal` (E6-4.11); `None` when the dialect cannot
    /// express its type (E6-7.12).
    fn literal(&self, literal: &Literal) -> Option<String>;

    /// The text constant `text`, escaped as the dialect reads string literals.
    fn text_literal(&self, text: &str) -> String;

    /// The model `open_end` (VAL-1.2) as a constant of `logical_type`; `None` when the dialect
    /// cannot express it.
    fn open_end_constant(&self, open_end: &OpenEnd, logical_type: &LogicalType) -> Option<String>;

    /// NULL when `value` equals `constant`, else `value`.
    fn null_if(&self, value: &str, constant: &str) -> String;

    /// `value`, or zero when it is NULL.
    fn zero_if_null(&self, value: &str) -> String;
}

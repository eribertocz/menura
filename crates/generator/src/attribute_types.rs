//! The logical types of attribute parameters (E6-5.7), the same in every dialect.

use menura_contracts::types::common::{IntegerBits, LogicalType};
use menura_model::internal_model::{AttributeType, ScalarType};

/// The logical type of a parameter bound from an attribute declared as `attribute_type`
/// (E6-5.7).
#[must_use]
pub fn attribute_logical_type(attribute_type: AttributeType) -> LogicalType {
    match attribute_type {
        AttributeType::Scalar(scalar) => scalar_logical_type(scalar),
        AttributeType::List(scalar) => LogicalType::List {
            element: Box::new(scalar_logical_type(scalar)),
        },
    }
}

fn scalar_logical_type(scalar: ScalarType) -> LogicalType {
    match scalar {
        ScalarType::Text => LogicalType::Text,
        ScalarType::Integer => LogicalType::Integer {
            bits: IntegerBits::SixtyFour,
            signed: true,
        },
        ScalarType::Decimal { precision, scale } => LogicalType::Decimal { precision, scale },
        ScalarType::Date => LogicalType::Date,
        ScalarType::Boolean => LogicalType::Boolean,
    }
}

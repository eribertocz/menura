//! The key conditions of joins in `DuckDB` (E6-4.13, CHK-6.6), through the generator.

use menura_contracts::types::common::{IntegerBits, LogicalType};

use menura_generator::{KeySide, key_equality, null_safe_key_equality};

use crate::dialect::DuckDb;

fn integer(bits: IntegerBits) -> LogicalType {
    LogicalType::Integer { bits, signed: true }
}

fn side<'key>(sql: &'key str, logical_type: &'key LogicalType) -> KeySide<'key> {
    KeySide { sql, logical_type }
}

#[test]
fn e6_4_13_keys_of_one_type_are_compared_without_casts() {
    let big = integer(IntegerBits::SixtyFour);
    assert_eq!(
        key_equality(&DuckDb, side("\"L\"", &big), side("\"R\"", &big)).as_deref(),
        Some("\"L\" = \"R\"")
    );
}

fn decimal(precision: u8, scale: u8) -> LogicalType {
    LogicalType::Decimal { precision, scale }
}

/// The condition of the key pair `left`, `right`, from both sides.
fn both_ways(left: &LogicalType, right: &LogicalType) -> (Option<String>, Option<String>) {
    (
        key_equality(&DuckDb, side("\"L\"", left), side("\"R\"", right)),
        key_equality(&DuckDb, side("\"R\"", right), side("\"L\"", left)),
    )
}

#[test]
fn e6_4_13_integer_keys_of_two_widths_are_cast_to_their_common_type() {
    let (forward, backward) = both_ways(
        &integer(IntegerBits::ThirtyTwo),
        &integer(IntegerBits::SixtyFour),
    );
    assert_eq!(
        forward.as_deref(),
        Some("CAST(\"L\" AS HUGEINT) = CAST(\"R\" AS HUGEINT)")
    );
    assert_eq!(
        backward.as_deref(),
        Some("CAST(\"R\" AS HUGEINT) = CAST(\"L\" AS HUGEINT)")
    );
}

#[test]
fn e6_4_13_decimal_keys_of_two_sizes_are_cast_to_their_common_type() {
    let (forward, backward) = both_ways(&decimal(10, 2), &decimal(12, 2));
    assert_eq!(
        forward.as_deref(),
        Some("CAST(\"L\" AS DECIMAL(13,2)) = CAST(\"R\" AS DECIMAL(13,2))")
    );
    assert_eq!(
        backward.as_deref(),
        Some("CAST(\"R\" AS DECIMAL(13,2)) = CAST(\"L\" AS DECIMAL(13,2))")
    );
}

#[test]
fn chk_6_6_full_join_keys_match_null_values() {
    let big = integer(IntegerBits::SixtyFour);
    let small = integer(IntegerBits::ThirtyTwo);
    assert_eq!(
        null_safe_key_equality(&DuckDb, side("\"L\"", &big), side("\"R\"", &big)).as_deref(),
        Some("\"L\" IS NOT DISTINCT FROM \"R\"")
    );
    assert_eq!(
        null_safe_key_equality(&DuckDb, side("\"L\"", &small), side("\"R\"", &big)).as_deref(),
        Some("CAST(\"L\" AS HUGEINT) IS NOT DISTINCT FROM CAST(\"R\" AS HUGEINT)")
    );
}

#[test]
fn e6_4_13_keys_without_a_common_type_have_no_condition() {
    let big = integer(IntegerBits::SixtyFour);
    assert!(
        key_equality(
            &DuckDb,
            side("\"L\"", &big),
            side("\"R\"", &LogicalType::Text)
        )
        .is_none()
    );
}

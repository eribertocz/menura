//! The float literals of the lexer: a number with an exponent read as a 64-bit float, with its
//! range checked (E0F-9.3).

use menura_model::expression::FloatLiteral;

use crate::error::ExpressionErrorKind;

/// The float literal with these mantissa digits and `exponent` (E0F-9.3), or the kind of its
/// error. The grammar accepts any digits after `E`. A value outside the finite range of a
/// 64-bit float is `E0F-02`; a value too small for one is read as the nearest float, zero, and
/// written as `0E0`, so that no exponent a float cannot write reaches the generated SQL.
pub(super) fn float(
    integer_digits: &str,
    fraction_digits: &str,
    exponent: Exponent,
) -> Result<FloatLiteral, fn(String) -> ExpressionErrorKind> {
    let non_zero = has_non_zero_digit(integer_digits, fraction_digits);
    let exponent = match exponent {
        Exponent::Invalid => return Err(ExpressionErrorKind::InvalidNumber),
        // A non-zero mantissa times a power of ten past `i32` is past every finite float.
        Exponent::TooLarge if non_zero => return Err(ExpressionErrorKind::FloatOutOfRange),
        Exponent::TooLarge | Exponent::TooSmall => return zero_float(),
        Exponent::Fits(exponent) => exponent,
    };
    let Some(number) = FloatLiteral::new(integer_digits, fraction_digits, exponent) else {
        return Err(ExpressionErrorKind::InvalidNumber);
    };
    match float_value(&number) {
        Some(value) if !value.is_finite() => Err(ExpressionErrorKind::FloatOutOfRange),
        Some(value) if value == 0.0 && (non_zero || exponent.unsigned_abs() > LARGEST_EXPONENT) => {
            zero_float()
        }
        Some(_) => Ok(number),
        None => Err(ExpressionErrorKind::InvalidNumber),
    }
}

/// The largest power of ten a finite 64-bit float reaches, about `1.8E308`.
const LARGEST_EXPONENT: u32 = 308;

/// The float literal `0E0`.
fn zero_float() -> Result<FloatLiteral, fn(String) -> ExpressionErrorKind> {
    match FloatLiteral::new("0", "", 0) {
        Some(zero) => Ok(zero),
        None => Err(ExpressionErrorKind::InvalidNumber),
    }
}

/// The exponent of a number literal, as written after `E`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Exponent {
    /// A power of ten that fits in an `i32`.
    Fits(i32),
    /// A positive power of ten past `i32`.
    TooLarge,
    /// A negative power of ten past `i32`.
    TooSmall,
    /// No digits.
    Invalid,
}

/// Whether a mantissa written with `integer_digits` and `fraction_digits` is not zero.
fn has_non_zero_digit(integer_digits: &str, fraction_digits: &str) -> bool {
    integer_digits
        .chars()
        .chain(fraction_digits.chars())
        .any(|digit| digit != '0')
}

/// The value of `number` as a 64-bit float, read with the correctly rounded conversion of the
/// standard library, so that it depends only on the digits and the exponent; infinite when it
/// is past the finite range (E0F-9.3).
fn float_value(number: &FloatLiteral) -> Option<f64> {
    let or_zero = |digits: &str| if digits.is_empty() { "0" } else { digits }.to_owned();
    format!(
        "{}.{}e{}",
        or_zero(number.integer_digits()),
        or_zero(number.fraction_digits()),
        number.exponent()
    )
    .parse::<f64>()
    .ok()
}

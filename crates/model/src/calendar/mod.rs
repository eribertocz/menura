//! The proleptic Gregorian calendar, the one calendar of every stage: civil days, ISO weeks
//! (starting Monday), the periods of a time grain (QRY-4.1, QRY-4.2, CAT-5.1) and their shift
//! (CTX-3a.2).
//!
//! These are pure values: no clock, no time zone. A [`DateValue`] is a day of the years
//! 1–9999 (QRY-2); a [`Day`] reaches further, so that a computation can step outside that
//! range and report it, as [`Day::date`] does, instead of overflowing.
//!
//! [`DateValue`]: crate::expression::DateValue

mod day;
mod period;
mod period_text;
mod shift;

#[cfg(test)]
mod tests;

pub use day::Day;
pub use period::{Period, iso_weeks_in_year};
pub use period_text::parse_date;

/// The number of days of `month` (1–12) of `year`; 31 for any other month.
///
/// ```
/// use menura_model::calendar::days_in_month;
/// assert_eq!(days_in_month(2024, 2), 29);
/// assert_eq!(days_in_month(1900, 2), 28);
/// ```
#[must_use]
pub fn days_in_month(year: i64, month: u8) -> u8 {
    match month {
        2 if is_leap_year(year) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

/// Whether `year` has 29 February.
fn is_leap_year(year: i64) -> bool {
    year.rem_euclid(4) == 0 && (year.rem_euclid(100) != 0 || year.rem_euclid(400) == 0)
}

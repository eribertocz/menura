//! Dates and periods written as text: `YYYY-MM-DD` (CON-4) and the canonical periods (CAT-5.1,
//! CAT-8.6).

use menura_contracts::types::common::Grain;

use super::day::Day;
use super::period::Period;
use crate::expression::DateValue;

/// The date written `YYYY-MM-DD` (CON-4), or `None` when `text` has another shape or names no
/// day of the years 1–9999.
///
/// ```
/// use menura_model::calendar::parse_date;
/// assert!(parse_date("2024-02-29").is_some());
/// assert!(parse_date("2026-02-29").is_none());
/// assert!(parse_date("2026-2-01").is_none());
/// ```
#[must_use]
pub fn parse_date(text: &str) -> Option<DateValue> {
    let mut parts = text.split('-');
    let year = digits(parts.next()?, 4)?;
    let month = digits(parts.next()?, 2)?;
    let day = digits(parts.next()?, 2)?;
    if parts.next().is_some() {
        return None;
    }
    DateValue::new(
        u16::try_from(year).ok()?,
        u8::try_from(month).ok()?,
        u8::try_from(day).ok()?,
    )
}

impl Period {
    /// The period that `text` denotes by its shape (CAT-8.6): `YYYY` year, `YYYY-Qn` quarter,
    /// `YYYY-MM` month, `YYYY-Www` ISO week, `YYYY-MM-DD` day. `None` when `text` has none of
    /// these shapes or names no real calendar date or ISO week of the years 0001–9999.
    ///
    /// ```
    /// use menura_contracts::types::common::Grain;
    /// use menura_model::calendar::Period;
    /// let week = Period::parse("2026-W53").expect("a week");
    /// assert_eq!(week.grain(), Grain::Week);
    /// assert!(Period::parse("2027-W53").is_none());
    /// ```
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let year = digits(text.get(0..4)?, 4).filter(|year| *year >= 1)?;
        let rest = text.get(4..)?;
        if rest.is_empty() {
            return Some(Self::containing(Day::from_civil(year, 1, 1)?, Grain::Year));
        }
        let rest = rest.strip_prefix('-')?;
        if let Some(quarter) = rest.strip_prefix('Q') {
            let quarter = digits(quarter, 1).filter(|quarter| (1..=4).contains(quarter))?;
            let first = Day::from_civil(year, u8::try_from(quarter * 3 - 2).ok()?, 1)?;
            return Some(Self::containing(first, Grain::Quarter));
        }
        if let Some(week) = rest.strip_prefix('W') {
            return Self::iso_week(year, u8::try_from(digits(week, 2)?).ok()?);
        }
        let month = u8::try_from(digits(rest.get(0..2)?, 2)?).ok()?;
        let rest = rest.get(2..)?;
        if rest.is_empty() {
            return Some(Self::containing(
                Day::from_civil(year, month, 1)?,
                Grain::Month,
            ));
        }
        let day = u8::try_from(digits(rest.strip_prefix('-')?, 2)?).ok()?;
        Some(Self::containing(
            Day::from_civil(year, month, day)?,
            Grain::Day,
        ))
    }
}

/// The value of `text` when it is exactly `length` ASCII digits.
fn digits(text: &str, length: usize) -> Option<i64> {
    let well_formed = text.len() == length && text.bytes().all(|byte| byte.is_ascii_digit());
    well_formed.then(|| {
        text.bytes()
            .fold(0, |value, byte| value * 10 + i64::from(byte - b'0'))
    })
}

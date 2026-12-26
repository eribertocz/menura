//! A calendar day, counted from 1970-01-01.

use crate::expression::DateValue;

use super::days_in_month;

/// The first year a [`Day`] reaches. Its 1 January is a Monday, so the week, month, quarter
/// and year that contain a day all start within the range.
const FIRST_YEAR: i64 = -5_999_999;
/// The last year a [`Day`] reaches. Its 31 December is a Sunday, so the week, month, quarter
/// and year that contain a day all end within the range.
const LAST_YEAR: i64 = 6_000_000;
/// The number of the first day, 1 January of [`FIRST_YEAR`].
const FIRST: i64 = number_of_civil(FIRST_YEAR, 1, 1);
/// The number of the last day, 31 December of [`LAST_YEAR`].
const LAST: i64 = number_of_civil(LAST_YEAR, 12, 31);

/// A day of the proleptic Gregorian calendar, counted from 1970-01-01 (day 0).
///
/// It reaches the years −5 999 999 to 6 000 000: every day count of a signed 32-bit integer,
/// and every year of a [`DateValue`].
///
/// ```
/// use menura_model::calendar::Day;
/// use menura_model::expression::DateValue;
/// let date = DateValue::new(2026, 11, 20).expect("a date");
/// assert_eq!(Day::of_date(date).weekday(), 4); // a Friday
/// assert_eq!(Day::from(0).to_civil(), (1970, 1, 1));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Day(i64);

impl Day {
    /// The day `number` days after 1970-01-01, or `None` outside the years of a [`Day`].
    #[must_use]
    pub fn from_number(number: i64) -> Option<Self> {
        (FIRST..=LAST).contains(&number).then_some(Self(number))
    }

    /// The number of days from 1970-01-01 to this day, negative before it.
    #[must_use]
    pub fn number(self) -> i64 {
        self.0
    }

    /// The day of `date`.
    #[must_use]
    pub fn of_date(date: DateValue) -> Self {
        Self(number_of_civil(
            i64::from(date.year()),
            i64::from(date.month()),
            i64::from(date.day()),
        ))
    }

    /// The day `day` of month `month` of year `year`, or `None` when that day does not exist or
    /// its year is outside the years of a [`Day`].
    #[must_use]
    pub fn from_civil(year: i64, month: u8, day: u8) -> Option<Self> {
        let valid = (FIRST_YEAR..=LAST_YEAR).contains(&year)
            && (1..=12).contains(&month)
            && day >= 1
            && day <= days_in_month(year, month);
        valid.then(|| Self::civil_in_range(year, month, day))
    }

    /// The day of an existing date `year-month-day` of the years of a [`Day`]; the caller
    /// derives it from a day of the range.
    pub(super) fn civil_in_range(year: i64, month: u8, day: u8) -> Self {
        Self(number_of_civil(year, i64::from(month), i64::from(day)))
    }

    /// The year, month (1–12) and day of the month (from 1) of this day.
    #[must_use]
    pub fn to_civil(self) -> (i64, u8, u8) {
        civil_of_number(self.0)
    }

    /// The date of this day, or `None` outside the years 1–9999.
    #[must_use]
    pub fn date(self) -> Option<DateValue> {
        let (year, month, day) = self.to_civil();
        DateValue::new(u16::try_from(year).ok()?, month, day)
    }

    /// The day `count` days after this one (before it when `count` is negative), or `None`
    /// outside the years of a [`Day`].
    #[must_use]
    pub fn plus(self, count: i64) -> Option<Self> {
        self.0.checked_add(count).and_then(Self::from_number)
    }

    /// The day of the week, from 0 for Monday to 6 for Sunday (ISO).
    #[must_use]
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "a Day holds a number from FIRST to LAST, about 2.2e9 days either side of \
                  1970-01-01, so a shift by a week or less cannot overflow an i64"
    )]
    pub fn weekday(self) -> u8 {
        // 1970-01-01 is a Thursday, day 3.
        let weekday = (self.0 + 3).rem_euclid(7);
        u8::try_from(weekday).unwrap_or_default()
    }

    /// The Monday of the ISO week of this day.
    #[must_use]
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "a Day holds a number from FIRST to LAST, about 2.2e9 days either side of \
                  1970-01-01, so a shift by a week or less cannot overflow an i64"
    )]
    pub fn monday(self) -> Self {
        // The first day of the range is a Monday, so this Monday is within it.
        Self(self.0 - i64::from(self.weekday()))
    }

    /// The Sunday of the ISO week of this day.
    #[must_use]
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "a Day holds a number from FIRST to LAST, about 2.2e9 days either side of \
                  1970-01-01, so a shift by a week or less cannot overflow an i64"
    )]
    pub fn sunday(self) -> Self {
        // The last day of the range is a Sunday, so this Sunday is within it.
        Self(self.0 - i64::from(self.weekday()) + 6)
    }

    /// The ISO week-numbering year and the ISO week (1–53) of this day. A week belongs to the
    /// year of its Thursday; week 1 is the week that contains 4 January.
    #[must_use]
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "a Day holds a number from FIRST to LAST, about 2.2e9 days either side of \
                  1970-01-01, so a shift by a week or less cannot overflow an i64"
    )]
    pub fn iso_week(self) -> (i64, u8) {
        let thursday = self.0 - i64::from(self.weekday()) + 3;
        let (year, _, _) = civil_of_number(thursday);
        let week = (thursday - number_of_civil(year, 1, 1)) / 7 + 1;
        (year, u8::try_from(week).unwrap_or_default())
    }
}

impl From<i32> for Day {
    /// The day `number` days after 1970-01-01: every such count is within the years of a
    /// [`Day`].
    fn from(number: i32) -> Self {
        Self(i64::from(number))
    }
}

/// The number of days from 1970-01-01 to `year-month-day`, for a month 1–12 and a day of it.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "every caller passes a year from FIRST_YEAR to LAST_YEAR (about 6e6), so no product \
              or sum of the civil-from-days algorithm comes near the range of an i64"
)]
const fn number_of_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year - era * 400;
    let shifted_month = (month + 9) % 12;
    let day_of_year = (153 * shifted_month + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// The year, month and day of the day `number` days after 1970-01-01.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "the number is that of a Day, from FIRST to LAST (about 2.2e9), so no product or sum \
              of the days-from-civil algorithm comes near the range of an i64"
)]
fn civil_of_number(number: i64) -> (i64, u8, u8) {
    let shifted = number + 719_468;
    let era = shifted.div_euclid(146_097);
    let day_of_era = shifted - era * 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = if shifted_month < 10 {
        shifted_month + 3
    } else {
        shifted_month - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    // The month is 1–12 and the day 1–31 by construction.
    (
        year,
        u8::try_from(month).unwrap_or_default(),
        u8::try_from(day).unwrap_or_default(),
    )
}

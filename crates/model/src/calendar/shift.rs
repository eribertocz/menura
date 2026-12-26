//! Moving a day or a period by whole units of a grain (QRY-4.2, CTX-3a.2).

use menura_contracts::types::common::Grain;

use super::day::Day;
use super::days_in_month;
use super::period::{Period, iso_weeks_in_year};

impl Day {
    /// This day `months` months later (earlier when negative), the day of the month clamped to
    /// the last day of the target month (31 March − 1 month = 28 or 29 February), or `None`
    /// outside the years of a [`Day`].
    #[must_use]
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "the year of a Day is within about 6e6 of year 0, so the month index before \
                  the checked shift fits an i64, and a remainder of 12 plus 1 is 1 to 12"
    )]
    pub fn plus_months(self, months: i64) -> Option<Self> {
        let (year, month, day) = self.to_civil();
        let index = (year * 12 + i64::from(month) - 1).checked_add(months)?;
        let year = index.div_euclid(12);
        let month = u8::try_from(index.rem_euclid(12) + 1).ok()?;
        Self::from_civil(year, month, day.min(days_in_month(year, month)))
    }

    /// This day `count` units of `grain` later (earlier when negative): days, weeks of 7 days,
    /// or months, quarters and years as [`Day::plus_months`] moves them. `None` outside the
    /// years of a [`Day`].
    #[must_use]
    pub fn plus_units(self, grain: Grain, count: i64) -> Option<Self> {
        match grain {
            Grain::Day => self.plus(count),
            Grain::Week => self.plus(count.checked_mul(7)?),
            Grain::Month => self.plus_months(count),
            Grain::Quarter => self.plus_months(count.checked_mul(3)?),
            Grain::Year | _ => self.plus_months(count.checked_mul(12)?),
        }
    }

    /// This day shifted back `offset` units of `grain` as CTX-3a.2 shifts a day.
    #[must_use]
    pub fn shifted_back(self, grain: Grain, offset: u64) -> Option<Self> {
        let offset = i64::try_from(offset).ok()?;
        self.plus_units(grain, offset.checked_neg()?)
    }
}

impl Period {
    /// The first day of this period shifted back `offset` units of `grain` (CTX-3a.2): a week
    /// shifted by months or quarters is the week that contains its Monday shifted as a day; a
    /// week shifted by years is the week with the same number in the shifted ISO
    /// week-numbering year, week 53 mapping to week 52 when that year has none; any other
    /// period starts on its first day shifted as a day.
    #[must_use]
    pub fn shifted_start(self, grain: Grain, offset: u64) -> Option<Day> {
        let first = self.first_day();
        match (self.grain(), grain) {
            (Grain::Week, Grain::Month | Grain::Quarter) => {
                Some(first.shifted_back(grain, offset)?.monday())
            }
            (Grain::Week, Grain::Year) => week_in_shifted_year(first, offset),
            _ => first.shifted_back(grain, offset),
        }
    }
}

/// The Monday of the week with the number of the ISO week of `day` in the ISO year `offset`
/// years earlier, or of its last week when it has fewer.
fn week_in_shifted_year(day: Day, offset: u64) -> Option<Day> {
    let (year, week) = day.iso_week();
    let year = year.checked_sub(i64::try_from(offset).ok()?)?;
    let week = week.min(iso_weeks_in_year(year));
    Some(Period::iso_week(year, week)?.first_day())
}

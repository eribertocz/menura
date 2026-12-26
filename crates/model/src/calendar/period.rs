//! The periods of a time grain: day, ISO week, month, quarter and year (QRY-4.1, CAT-5.1).

use menura_contracts::types::common::Grain;

use super::day::Day;
use super::days_in_month;

/// A period of a time grain, by its grain and its first day. Weeks are ISO weeks, starting on
/// Monday.
///
/// ```
/// use menura_contracts::types::common::Grain;
/// use menura_model::calendar::{Day, Period};
/// let day = Day::from_civil(2026, 11, 20).expect("a day");
/// let quarter = Period::containing(day, Grain::Quarter);
/// assert_eq!(quarter.first_day().to_civil(), (2026, 10, 1));
/// assert_eq!(quarter.last_day().to_civil(), (2026, 12, 31));
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Period {
    grain: Grain,
    first: Day,
}

impl Period {
    /// The period of `grain` that contains `day`.
    #[must_use]
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "the month of a day is 1 to 12, so the first month of its quarter is too"
    )]
    pub fn containing(day: Day, grain: Grain) -> Self {
        let (year, month, _) = day.to_civil();
        let first = match grain {
            Grain::Day => day,
            Grain::Week => day.monday(),
            Grain::Month => Day::civil_in_range(year, month, 1),
            Grain::Quarter => Day::civil_in_range(year, (month - 1) / 3 * 3 + 1, 1),
            Grain::Year | _ => Day::civil_in_range(year, 1, 1),
        };
        Self { grain, first }
    }

    /// The ISO week `week` of the ISO week-numbering year `year`, or `None` when that year has
    /// no such week or is outside the years of a [`Day`]. Week 1 is the week that contains
    /// 4 January; a week belongs to the year of its Thursday.
    #[must_use]
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "the week is checked to be 1 to 53 first, so the day offset is 0 to 364"
    )]
    pub fn iso_week(year: i64, week: u8) -> Option<Self> {
        if !(1..=53).contains(&week) {
            return None;
        }
        let first = Day::from_civil(year, 1, 4)?
            .monday()
            .plus((i64::from(week) - 1) * 7)?;
        let (thursday_year, _, _) = first.plus(3)?.to_civil();
        (thursday_year == year).then_some(Self {
            grain: Grain::Week,
            first,
        })
    }

    /// The grain of the period.
    #[must_use]
    pub fn grain(self) -> Grain {
        self.grain
    }

    /// The first day of the period.
    #[must_use]
    pub fn first_day(self) -> Day {
        self.first
    }

    /// The last day of the period.
    #[must_use]
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "the first day of a quarter is in month 1, 4, 7 or 10, so its last month is 12 \
                  at most"
    )]
    pub fn last_day(self) -> Day {
        let (year, month, _) = self.first.to_civil();
        let last_of = |month: u8| Day::civil_in_range(year, month, days_in_month(year, month));
        match self.grain {
            Grain::Day => self.first,
            Grain::Week => self.first.sunday(),
            Grain::Month => last_of(month),
            Grain::Quarter => last_of(month + 2),
            Grain::Year | _ => last_of(12),
        }
    }

    /// The period of the same grain `count` periods later (earlier when negative), or `None`
    /// when its first day is outside the years of a [`Day`].
    #[must_use]
    pub fn plus(self, count: i64) -> Option<Self> {
        let first = self.first.plus_units(self.grain, count)?;
        Some(Self {
            grain: self.grain,
            first,
        })
    }
}

/// The number of ISO weeks of the ISO week-numbering year `year`: 53 or 52.
///
/// ```
/// use menura_model::calendar::iso_weeks_in_year;
/// assert_eq!(iso_weeks_in_year(2026), 53);
/// assert_eq!(iso_weeks_in_year(2027), 52);
/// ```
#[must_use]
pub fn iso_weeks_in_year(year: i64) -> u8 {
    if Period::iso_week(year, 53).is_some() {
        53
    } else {
        52
    }
}

//! The whole units of a relative date range (QRY-4.2): day, ISO week (starting Monday), month,
//! quarter and year.

use menura_contracts::types::common::Grain;
use menura_model::calendar::{Day, Period};
use menura_model::expression::DateValue;

/// The `count` whole units ending with the unit that contains `date` (when `include_current`)
/// or with the unit before it, as the first and the last date, both inclusive. Returns `None`
/// when a bound falls outside the years 1–9999.
pub(crate) fn whole_units(
    date: DateValue,
    unit: Grain,
    count: u64,
    include_current: bool,
) -> Option<(DateValue, DateValue)> {
    let count = i64::try_from(count).ok()?;
    let current = Period::containing(Day::of_date(date), unit);
    let last = if include_current {
        current
    } else {
        current.plus(-1)?
    };
    let first = last.plus(count.checked_sub(1)?.checked_neg()?)?;
    Some((first.first_day().date()?, last.last_day().date()?))
}

#[cfg(test)]
mod tests {
    use menura_model::calendar::parse_date;

    use super::*;

    fn date(text: &str) -> DateValue {
        parse_date(text).expect("a date")
    }

    #[test]
    fn a_week_starts_on_monday() {
        // 2026-11-20 is a Friday.
        assert_eq!(
            whole_units(date("2026-11-20"), Grain::Week, 1, true),
            Some((date("2026-11-16"), date("2026-11-22")))
        );
    }

    #[test]
    fn qry_4_2_without_the_current_unit_the_range_ends_with_the_previous_one() {
        assert_eq!(
            whole_units(date("2026-11-20"), Grain::Quarter, 2, false),
            Some((date("2026-04-01"), date("2026-09-30")))
        );
    }

    #[test]
    fn bounds_outside_the_years_1_to_9999_are_none() {
        assert_eq!(whole_units(date("0001-01-01"), Grain::Day, 1, false), None);
        assert_eq!(
            whole_units(date("2026-01-01"), Grain::Year, u64::MAX, true),
            None
        );
        assert_eq!(
            whole_units(date("2026-01-01"), Grain::Month, u64::MAX / 2, true),
            None
        );
        assert_eq!(
            whole_units(date("9999-12-31"), Grain::Year, 1, true),
            Some((date("9999-01-01"), date("9999-12-31")))
        );
    }
}

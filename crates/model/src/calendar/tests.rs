//! Unit tests of the calendar: civil days, ISO weeks, periods and their shift (QRY-4.1,
//! QRY-4.2, CAT-5.1, CAT-8.6, CTX-3a.2).

use menura_contracts::types::common::Grain;

use super::{Day, Period, days_in_month, iso_weeks_in_year, parse_date};
use crate::expression::DateValue;

/// The day `year-month-day`.
fn day(year: i64, month: u8, day: u8) -> Day {
    Day::from_civil(year, month, day).expect("a day")
}

/// The period `text`, which must be canonical.
fn period(text: &str) -> Period {
    Period::parse(text).expect("a canonical period")
}

#[test]
fn day_numbers_round_trip() {
    for (year, month, date) in [
        (1, 1, 1),
        (1970, 1, 1),
        (2000, 2, 29),
        (2026, 11, 20),
        (9999, 12, 31),
    ] {
        let value = DateValue::new(year, month, date).expect("a date");
        assert_eq!(Day::of_date(value).date(), Some(value));
    }
    assert_eq!(day(1970, 1, 1).number(), 0);
    assert_eq!(day(1, 1, 1).number(), -719_162);
    assert_eq!(day(2026, 3, 2).number(), 20_514);
}

#[test]
fn qry_2_a_date_is_a_day_of_the_years_0001_to_9999() {
    // Two copies converted day counts outside these years to civil dates; the specification
    // represents only 0001-01-01 to 9999-12-31 (QRY-2, QRY-4.2).
    assert_eq!(day(0, 12, 31).date(), None);
    assert_eq!(day(10_000, 1, 1).date(), None);
    assert_eq!(parse_date("0000-01-01"), None);
    assert_eq!(parse_date("9999-12-31"), DateValue::new(9999, 12, 31));
}

#[test]
fn con_4_a_date_is_written_yyyy_mm_dd() {
    assert!(parse_date("2024-02-29").is_some());
    for text in [
        "2026-02-29",
        "2026-13-01",
        "2026-1-01",
        "2026-01-1",
        "2026-01-01-01",
        "2026-01",
        "+026-01-01",
    ] {
        assert_eq!(parse_date(text), None, "{text}");
    }
}

#[test]
fn days_outside_the_range_are_none() {
    assert_eq!(Day::from_civil(6_000_001, 1, 1), None);
    assert_eq!(Day::from_civil(-6_000_000, 12, 31), None);
    assert_eq!(Day::from_civil(2026, 2, 29), None);
    assert_eq!(Day::from_civil(2026, 13, 1), None);
    assert_eq!(Day::from_civil(2026, 1, 0), None);
    assert_eq!(Day::from_number(i64::MAX), None);
    assert_eq!(day(6_000_000, 12, 31).plus(1), None);
    assert_eq!(day(2026, 1, 1).plus(i64::MAX), None);
    let last = Day::from(i32::MAX);
    assert_eq!(Day::from_number(last.number()), Some(last));
    assert_eq!(Day::from(i32::MIN).monday().weekday(), 0);
}

#[test]
fn the_range_starts_on_a_monday_and_ends_on_a_sunday() {
    let first = day(-5_999_999, 1, 1);
    let last = day(6_000_000, 12, 31);
    assert_eq!(first.weekday(), 0);
    assert_eq!(last.weekday(), 6);
    assert_eq!(Period::containing(first, Grain::Week).first_day(), first);
    assert_eq!(Period::containing(last, Grain::Week).last_day(), last);
    assert_eq!(Period::containing(last, Grain::Year).last_day(), last);
}

#[test]
fn qry_4_1_a_week_starts_on_monday() {
    // 2026-11-20 is a Friday.
    let week = Period::containing(day(2026, 11, 20), Grain::Week);
    assert_eq!(week.first_day(), day(2026, 11, 16));
    assert_eq!(week.last_day(), day(2026, 11, 22));
    assert_eq!(day(2026, 11, 22).sunday(), day(2026, 11, 22));
}

#[test]
fn days_in_a_month_follow_the_gregorian_leap_years() {
    assert_eq!(days_in_month(2024, 2), 29);
    assert_eq!(days_in_month(2000, 2), 29);
    assert_eq!(days_in_month(1900, 2), 28);
    assert_eq!(days_in_month(0, 2), 29);
    assert_eq!(days_in_month(-100, 2), 28);
    assert_eq!(days_in_month(2026, 4), 30);
    assert_eq!(days_in_month(2026, 12), 31);
}

#[test]
fn cat_5_1_each_shape_denotes_its_grain() {
    assert_eq!(period("2026").grain(), Grain::Year);
    assert_eq!(period("2026-Q4").grain(), Grain::Quarter);
    assert_eq!(period("2026-10").grain(), Grain::Month);
    assert_eq!(period("2026-W44").grain(), Grain::Week);
    assert_eq!(period("2026-10-31").grain(), Grain::Day);
}

#[test]
fn cat_5_1_iso_weeks_belong_to_the_year_of_their_thursday() {
    let week = period("2020-W53");
    assert_eq!(week.first_day(), day(2020, 12, 28));
    assert_eq!(week.last_day(), day(2021, 1, 3));
    assert_eq!(Period::containing(day(2021, 1, 3), Grain::Week), week);
    assert_eq!(period("2021-W01").first_day(), day(2021, 1, 4));
    assert_eq!(day(2021, 1, 3).iso_week(), (2020, 53));
    assert_eq!(day(2024, 12, 30).iso_week(), (2025, 1));
}

#[test]
fn cat_5_1_iso_years_with_53_weeks() {
    let long_years: Vec<i64> = (2000..=2030)
        .filter(|year| iso_weeks_in_year(*year) == 53)
        .collect();
    assert_eq!(long_years, [2004, 2009, 2015, 2020, 2026]);
    assert_eq!(Period::iso_week(2026, 0), None);
    assert_eq!(Period::iso_week(2026, 54), None);
    assert_eq!(Period::iso_week(6_000_001, 1), None);
}

#[test]
fn cat_5_1_periods_span_their_days() {
    assert_eq!(period("2024-02").last_day(), day(2024, 2, 29));
    assert_eq!(period("2026-Q4").first_day(), day(2026, 10, 1));
    assert_eq!(period("2026-Q4").last_day(), day(2026, 12, 31));
    assert_eq!(period("2026").last_day(), day(2026, 12, 31));
    assert_eq!(period("2026-10-31").last_day(), day(2026, 10, 31));
    let quarter = Period::containing(day(2026, 11, 15), Grain::Quarter);
    assert_eq!(quarter, period("2026-Q4"));
    assert_eq!(
        Period::containing(day(2026, 11, 15), Grain::Month),
        period("2026-11")
    );
}

#[test]
fn cat_8_6_rejects_periods_that_name_no_real_date_or_week() {
    for text in [
        "2026-02-29",
        "2025-W53",
        "2026-W00",
        "2026-13",
        "2026-Q5",
        "0000",
        "2026-W4",
        "2026-1-01",
        "26-10",
        "2026-10-31x",
        "2026-00-10",
        "2026-Q",
        "2026/10",
        "20é6",
    ] {
        assert_eq!(Period::parse(text), None, "{text}");
    }
    assert!(Period::parse("2026-W53").is_some());
    assert!(Period::parse("2024-02-29").is_some());
    assert!(Period::parse("0001-W01").is_some());
}

#[test]
fn qry_4_2_periods_move_by_whole_units() {
    let week = Period::containing(day(2026, 11, 20), Grain::Week);
    assert_eq!(week.plus(-1).map(Period::first_day), Some(day(2026, 11, 9)));
    assert_eq!(
        period("2026-Q4").plus(1).map(Period::first_day),
        Some(day(2027, 1, 1))
    );
    assert_eq!(
        period("2026").plus(-3).map(Period::last_day),
        Some(day(2023, 12, 31))
    );
    assert_eq!(period("2026").plus(i64::MAX), None);
    assert_eq!(week.plus(i64::MIN), None);
    assert_eq!(
        period("2026-01-01").plus(-1).map(Period::grain),
        Some(Grain::Day)
    );
}

#[test]
fn ctx_3a_2_a_day_shifted_by_a_month_takes_the_last_day_of_the_target_month() {
    let shifted = period("2024-03-31").shifted_start(Grain::Month, 1);
    assert_eq!(shifted, Some(day(2024, 2, 29)));
}

#[test]
fn ctx_3a_2_29_february_shifted_by_a_year_is_28_february() {
    let shifted = period("2024-02-29").shifted_start(Grain::Year, 1);
    assert_eq!(shifted, Some(day(2023, 2, 28)));
}

#[test]
fn ctx_3a_2_week_53_shifted_by_a_year_is_week_52() {
    let shifted = period("2020-W53").shifted_start(Grain::Year, 1);
    assert_eq!(shifted, Some(day(2019, 12, 23)));
}

#[test]
fn ctx_3a_2_a_week_shifted_by_a_quarter_is_the_week_of_its_shifted_monday() {
    let shifted = period("2024-W09").shifted_start(Grain::Quarter, 1);
    assert_eq!(shifted, Some(day(2023, 11, 20)));
}

#[test]
fn ctx_3a_2_weeks_shift_by_7_days_per_unit() {
    let shifted = period("2024-W09").shifted_start(Grain::Week, 2);
    assert_eq!(shifted, Some(day(2024, 2, 12)));
    assert_eq!(
        period("2024-03-01").shifted_start(Grain::Day, 1),
        Some(day(2024, 2, 29))
    );
}

#[test]
fn ctx_3a_2_shifts_beyond_the_range_are_none() {
    assert_eq!(
        period("2024-W09").shifted_start(Grain::Year, u64::MAX),
        None
    );
    assert_eq!(
        period("2024-W09").shifted_start(Grain::Year, 7_000_000),
        None
    );
    assert_eq!(
        period("2024-03").shifted_start(Grain::Week, u64::MAX / 2),
        None
    );
    assert_eq!(day(2024, 3, 1).plus_months(i64::MAX), None);
}

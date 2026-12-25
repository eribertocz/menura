//! The day a time value belongs to (POP-3.5, E6-7.6): a `date` as it is, a `timestamp with
//! time zone` read in the query time zone. And the periods of a grain over dates: their start,
//! the date a number of periods later, and the series of period starts between two dates.

use menura_contracts::types::common::{Grain, LogicalType};
use menura_generator::{DialectCalendar, ExpressionWriter, ToDateSeries};
use menura_representations::logical_plan::ToDateGrains;

use crate::dialect::ClickHouse;
use crate::types::digits;

/// The only column of a series of period starts, inside its own subquery.
const START: &str = "\"menura_start\"";

impl DialectCalendar for ClickHouse {
    fn period_start(&self, grain: Grain, date: &str) -> String {
        period_start(grain, date)
    }

    fn period_last_day(&self, grain: Grain, period: &str) -> String {
        format!("addDays({}, -1)", periods_after(grain, period, "1"))
    }

    fn periods_between(&self, grain: Grain, start: &str, end: &str) -> String {
        periods_between(grain, start, end)
    }

    /// The period boundaries from `earlier` to `later` (WIN-4.1), ISO weeks starting on Monday
    /// (E6-7.6).
    fn period_index_difference(&self, grain: Grain, earlier: &str, later: &str) -> String {
        periods_between(grain, earlier, later)
    }

    fn next_period_start(&self, grain: Grain, start: &str) -> String {
        periods_after(grain, start, "1")
    }

    fn same_period_start(&self, grain: Grain, left: &str, right: &str) -> String {
        format!(
            "{} = {}",
            period_start(grain, left),
            period_start(grain, right)
        )
    }

    fn same_iso_year(&self, left: &str, right: &str) -> String {
        format!("toISOYear({left}) = toISOYear({right})")
    }

    fn period_series(&self, grain: Grain, first: &str, last: &str) -> String {
        format!("arrayJoin({})", period_series(grain, first, last))
    }

    fn period_series_table(&self, grain: Grain, from: &str, to: &str) -> String {
        let first = period_start(grain, from);
        format!(
            "(SELECT arrayJoin({}) AS {START}) AS \"menura_periods\"",
            period_series(grain, &first, to)
        )
    }

    fn period_series_column(&self) -> String {
        START.to_owned()
    }

    /// An `ARRAY JOIN` of the series from the row's period p to p plus one period of the
    /// modifier's grain, by steps of the query grain.
    fn to_date_series(&self, grains: ToDateGrains, day: &str) -> ToDateSeries {
        let first = period_start(grains.query, day);
        let last = periods_after(grains.to_date, &first, "1");
        let join = format!(
            "ARRAY JOIN {} AS {START}",
            period_series(grains.query, &first, &last)
        );
        ToDateSeries {
            first,
            join,
            start: START.to_owned(),
        }
    }

    /// The series hold `Date32` values already.
    fn series_period(&self, start: &str) -> String {
        start.to_owned()
    }

    /// Read from its shape: `YYYY`, `YYYY-Qn`, `YYYY-Www` (ISO 8601 week), `YYYY-MM` or
    /// `YYYY-MM-DD`.
    fn first_day_of_period(&self, period: &str) -> String {
        let year = year(period);
        format!(
            "CASE \
             WHEN length({period}) = 4 THEN makeDate32({year}, 1, 1) \
             WHEN substring({period}, 6, 1) = 'Q' THEN \
             makeDate32({year}, toInt32(substring({period}, 7, 1)) * 3 - 2, 1) \
             WHEN substring({period}, 6, 1) = 'W' THEN {} \
             WHEN length({period}) = 7 THEN \
             makeDate32({year}, toInt32(substring({period}, 6, 2)), 1) \
             ELSE toDate32({period}) END",
            week_start(period)
        )
    }

    /// Read from its shape as [`Self::first_day_of_period`] reads it.
    fn last_day_of_period(&self, period: &str) -> String {
        let year = year(period);
        format!(
            "CASE \
             WHEN length({period}) = 4 THEN makeDate32({year}, 12, 31) \
             WHEN substring({period}, 6, 1) = 'Q' THEN addDays(addMonths(\
             makeDate32({year}, toInt32(substring({period}, 7, 1)) * 3 - 2, 1), 3), -1) \
             WHEN substring({period}, 6, 1) = 'W' THEN addDays({}, 6) \
             WHEN length({period}) = 7 THEN \
             toLastDayOfMonth(makeDate32({year}, toInt32(substring({period}, 6, 2)), 1)) \
             ELSE toDate32({period}) END",
            week_start(period)
        )
    }

    /// `toDate32(x, tz)` for a timestamp with time zone (E6-7.6).
    fn day_of(
        &self,
        writer: &mut ExpressionWriter<'_, '_>,
        value: &str,
        logical_type: &LogicalType,
    ) -> Option<String> {
        match logical_type {
            LogicalType::Date => Some(value.to_owned()),
            LogicalType::Timestamp {
                with_time_zone: true,
                ..
            } => {
                let zone = writer.time_zone();
                Some(format!("toDate32({value}, {zone})"))
            }
            _ => None,
        }
    }

    /// The date itself, or its midnight in the query time zone as a UTC timestamp of the
    /// type's precision.
    fn start_of_day(
        &self,
        writer: &mut ExpressionWriter<'_, '_>,
        start: &str,
        logical_type: &LogicalType,
    ) -> Option<String> {
        match logical_type {
            LogicalType::Date => Some(start.to_owned()),
            LogicalType::Timestamp {
                precision,
                with_time_zone: true,
            } => {
                let zone = writer.time_zone();
                Some(format!(
                    "toTimeZone(toDateTime64({start}, {}, {zone}), 'UTC')",
                    digits(*precision)
                ))
            }
            _ => None,
        }
    }
}

/// The year of `period`, its first four characters.
fn year(period: &str) -> String {
    format!("toInt32(substring({period}, 1, 4))")
}

/// The Monday of the ISO week `YYYY-Www`: the week of 4 January is week 1.
fn week_start(period: &str) -> String {
    format!(
        "addDays(toMonday(makeDate32({}, 1, 4)), 7 * (toInt32(substring({period}, 7, 2)) - 1))",
        year(period)
    )
}

/// The first day of the period at `grain` that contains the date `date`, as a `Date32`
/// (E6-7.6): ISO weeks start on Monday.
fn period_start(grain: Grain, date: &str) -> String {
    match grain {
        Grain::Day => format!("toDate32({date})"),
        Grain::Week => format!("toDate32(toMonday({date}))"),
        Grain::Month => format!("toDate32(toStartOfMonth({date}))"),
        Grain::Quarter => format!("toDate32(toStartOfQuarter({date}))"),
        Grain::Year | _ => format!("toDate32(toStartOfYear({date}))"),
    }
}

/// The date `count` periods at `grain` after the date `date`.
fn periods_after(grain: Grain, date: &str, count: &str) -> String {
    let function = match grain {
        Grain::Day => "addDays",
        Grain::Week => "addWeeks",
        Grain::Month => "addMonths",
        Grain::Quarter => "addQuarters",
        Grain::Year | _ => "addYears",
    };
    format!("{function}({date}, {count})")
}

/// The array of the dates from `first`, the start of a period at `grain`, by steps of one
/// period, up to `last` included: empty when `last` is before `first`. `first` is read
/// through `assumeNotNull`, since an array cannot be `Nullable`; a row whose `first` is NULL
/// is the caller's to remove.
fn period_series(grain: Grain, first: &str, last: &str) -> String {
    let (unit, step) = match grain {
        Grain::Day => ("day", 1),
        Grain::Week => ("day", 7),
        Grain::Month => ("month", 1),
        Grain::Quarter => ("month", 3),
        Grain::Year | _ => ("month", 12),
    };
    let first = format!("assumeNotNull({first})");
    let difference = format!("dateDiff('{unit}', {first}, {last})");
    let count =
        format!("toUInt64(if(ifNull({difference} < 0, 1), 0, intDiv({difference}, {step}) + 1))");
    format!(
        "arrayMap(menura_offset -> {}, range({count}))",
        periods_after(grain, &first, "menura_offset")
    )
}

/// The number of period boundaries at `grain` from the date `start` to the date `end`, ISO
/// weeks starting on Monday.
fn periods_between(grain: Grain, start: &str, end: &str) -> String {
    match grain {
        Grain::Week => format!("intDiv(dateDiff('day', toMonday({start}), toMonday({end})), 7)"),
        Grain::Day => format!("dateDiff('day', {start}, {end})"),
        Grain::Month => format!("dateDiff('month', {start}, {end})"),
        Grain::Quarter => format!("dateDiff('quarter', {start}, {end})"),
        Grain::Year | _ => format!("dateDiff('year', {start}, {end})"),
    }
}

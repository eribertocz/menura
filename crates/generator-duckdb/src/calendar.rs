//! The calendar of [`DuckDb`] (E6-5.2): periods truncated with `date_trunc`, series from
//! `generate_series`, and the day of a time value: a `date` as it is, a `timestamp` cast to its
//! date, a `timestamp with time zone` converted to the query time zone first.

use menura_contracts::types::common::{Grain, LogicalType};
use menura_generator::{DialectCalendar, ExpressionWriter, ToDateSeries};
use menura_representations::logical_plan::ToDateGrains;

use crate::dialect::DuckDb;
use crate::types::physical_type;

/// The synthesized column of a period start of a series (E6-4.12).
const START: &str = "\"menura.start\"";

impl DialectCalendar for DuckDb {
    fn period_start(&self, grain: Grain, date: &str) -> String {
        format!("CAST(date_trunc('{}', {date}) AS DATE)", grain_name(grain))
    }

    fn period_last_day(&self, grain: Grain, period: &str) -> String {
        format!(
            "CAST({period} + {} - INTERVAL 1 DAY AS DATE)",
            grain_interval(grain)
        )
    }

    fn periods_between(&self, grain: Grain, start: &str, end: &str) -> String {
        format!("date_diff('{}', {start}, {end})", grain_name(grain))
    }

    /// From the parts of WIN-4.1: days for `day`, days divided by 7 between two Mondays for
    /// `week`, and the year, quarter and month counts otherwise.
    fn period_index_difference(&self, grain: Grain, earlier: &str, later: &str) -> String {
        match grain {
            Grain::Day => format!("({later} - {earlier})"),
            Grain::Week => format!("(({later} - {earlier}) // 7)"),
            Grain::Month => months(later, earlier, "month", 12),
            Grain::Quarter => months(later, earlier, "quarter", 4),
            Grain::Year | _ => {
                format!("(date_part('year', {later}) - date_part('year', {earlier}))")
            }
        }
    }

    fn next_period_start(&self, grain: Grain, start: &str) -> String {
        format!("CAST({start} + {} AS DATE)", grain_interval(grain))
    }

    fn same_period_start(&self, grain: Grain, left: &str, right: &str) -> String {
        let grain = grain_name(grain);
        format!("date_trunc('{grain}', {left}) = date_trunc('{grain}', {right})")
    }

    fn same_iso_year(&self, left: &str, right: &str) -> String {
        format!("isoyear({left}) = isoyear({right})")
    }

    fn period_series(&self, grain: Grain, first: &str, last: &str) -> String {
        format!(
            "unnest(generate_series(CAST({first} AS TIMESTAMP), CAST({last} AS TIMESTAMP), {}))",
            grain_interval(grain)
        )
    }

    fn period_series_table(&self, grain: Grain, from: &str, to: &str) -> String {
        let first = format!(
            "CAST(date_trunc('{}', {from}) AS TIMESTAMP)",
            grain_name(grain)
        );
        format!(
            "generate_series({first}, CAST({to} AS TIMESTAMP), {}) AS \"menura_periods\"({START})",
            grain_interval(grain)
        )
    }

    fn period_series_column(&self) -> String {
        START.to_owned()
    }

    fn to_date_series(&self, grains: ToDateGrains, day: &str) -> ToDateSeries {
        let first = format!(
            "CAST(date_trunc('{}', {day}) AS TIMESTAMP)",
            grain_name(grains.query)
        );
        let join = format!(
            "CROSS JOIN generate_series({first}, {first} + {}, {}) AS \"menura_series\"({START})",
            grain_interval(grains.to_date),
            grain_interval(grains.query)
        );
        ToDateSeries {
            first,
            join,
            start: format!("\"menura_series\".{START}"),
        }
    }

    /// The series hold `TIMESTAMP` values: each start is cast to its date.
    fn series_period(&self, start: &str) -> String {
        format!("CAST({start} AS DATE)")
    }

    /// Read from its shape: `YYYY`, `YYYY-Qn`, `YYYY-Www` (ISO 8601 week), `YYYY-MM` or
    /// `YYYY-MM-DD`.
    fn first_day_of_period(&self, period: &str) -> String {
        let year = format!("CAST(substr({period}, 1, 4) AS INTEGER)");
        format!(
            "CASE \
             WHEN length({period}) = 4 THEN make_date({year}, 1, 1) \
             WHEN substr({period}, 6, 1) = 'Q' THEN \
             make_date({year}, CAST(substr({period}, 7, 1) AS INTEGER) * 3 - 2, 1) \
             WHEN substr({period}, 6, 1) = 'W' THEN \
             CAST(date_trunc('week', make_date({year}, 1, 4)) AS DATE) \
             + 7 * (CAST(substr({period}, 7, 2) AS INTEGER) - 1) \
             WHEN length({period}) = 7 THEN \
             make_date({year}, CAST(substr({period}, 6, 2) AS INTEGER), 1) \
             ELSE CAST({period} AS DATE) END"
        )
    }

    /// Its first day, plus the length of a period of its grain, minus one day.
    fn last_day_of_period(&self, period: &str) -> String {
        format!(
            "CAST({} + CASE \
             WHEN length({period}) = 4 THEN INTERVAL 1 YEAR \
             WHEN substr({period}, 6, 1) = 'Q' THEN INTERVAL 3 MONTH \
             WHEN substr({period}, 6, 1) = 'W' THEN INTERVAL 7 DAY \
             WHEN length({period}) = 7 THEN INTERVAL 1 MONTH \
             ELSE INTERVAL 1 DAY END - INTERVAL 1 DAY AS DATE)",
            self.first_day_of_period(period)
        )
    }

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
                Some(format!("CAST(({value}) AT TIME ZONE {zone} AS DATE)"))
            }
            LogicalType::Timestamp { .. } => Some(format!("CAST({value} AS DATE)")),
            _ => None,
        }
    }

    fn start_of_day(
        &self,
        writer: &mut ExpressionWriter<'_, '_>,
        start: &str,
        logical_type: &LogicalType,
    ) -> Option<String> {
        let physical = physical_type(logical_type)?;
        match logical_type {
            LogicalType::Date => Some(start.to_owned()),
            LogicalType::Timestamp {
                with_time_zone: true,
                ..
            } => {
                let zone = writer.time_zone();
                Some(format!(
                    "CAST(CAST({start} AS TIMESTAMP) AT TIME ZONE {zone} AS {physical})"
                ))
            }
            LogicalType::Timestamp { .. } => Some(format!("CAST({start} AS {physical})")),
            _ => None,
        }
    }
}

/// The difference of `year × per_year + part` between `later` and `earlier`.
fn months(later: &str, earlier: &str, part: &str, per_year: u8) -> String {
    format!(
        "((date_part('year', {later}) * {per_year} + date_part('{part}', {later})) - \
         (date_part('year', {earlier}) * {per_year} + date_part('{part}', {earlier})))"
    )
}

/// The interval of one period at `grain`.
pub(crate) fn grain_interval(grain: Grain) -> &'static str {
    match grain {
        Grain::Day => "INTERVAL 1 DAY",
        Grain::Week => "INTERVAL 7 DAY",
        Grain::Month => "INTERVAL 1 MONTH",
        Grain::Quarter => "INTERVAL 3 MONTH",
        Grain::Year | _ => "INTERVAL 1 YEAR",
    }
}

/// The `date_trunc` and `date_diff` name of `grain`.
pub(crate) fn grain_name(grain: Grain) -> &'static str {
    match grain {
        Grain::Day => "day",
        Grain::Week => "week",
        Grain::Month => "month",
        Grain::Quarter => "quarter",
        Grain::Year | _ => "year",
    }
}

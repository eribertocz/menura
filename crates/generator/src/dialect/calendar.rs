//! The calendar of a dialect: periods, their starts and series (E6-5.2, E6-7.6).

use menura_contracts::types::common::{Grain, LogicalType};
use menura_representations::logical_plan::ToDateGrains;

use crate::expression::ExpressionWriter;

/// The candidate periods of a `to_date` row (E4-8.5): the clause that adds them to each row,
/// the start of each candidate and the start of the row's period.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToDateSeries {
    /// The start of the row's period at the query grain.
    pub first: String,
    /// The clause that repeats each row once for each candidate period.
    pub join: String,
    /// The start of each candidate, read through [`DialectCalendar::series_period`].
    pub start: String,
}

/// How a dialect computes periods and the days of time values.
pub trait DialectCalendar {
    /// The first day of the period at `grain` of the date `date`, as a date.
    fn period_start(&self, grain: Grain, date: &str) -> String;

    /// The last day of the period at `grain` that starts on `period`, as a date.
    fn period_last_day(&self, grain: Grain, period: &str) -> String;

    /// The number of periods at `grain` from the period start `start` to the period start
    /// `end`.
    fn periods_between(&self, grain: Grain, start: &str, end: &str) -> String;

    /// index(`later`) − index(`earlier`) of two period starts at `grain` (WIN-4.1).
    fn period_index_difference(&self, grain: Grain, earlier: &str, later: &str) -> String;

    /// The start of the period at `grain` after the one that starts on `start`, as a date.
    fn next_period_start(&self, grain: Grain, start: &str) -> String;

    /// Whether the period starts `left` and `right` lie in the same period at `grain`.
    fn same_period_start(&self, grain: Grain, left: &str, right: &str) -> String;

    /// Whether `left` and `right` lie in the same ISO week-numbering year.
    fn same_iso_year(&self, left: &str, right: &str) -> String;

    /// A set-returning select item: every period start at `grain` from the start `first` to
    /// `last`, both included.
    fn period_series(&self, grain: Grain, first: &str, last: &str) -> String;

    /// The relation of every period start at `grain` from the period of `from` to `to`, with
    /// its alias; each start is in [`Self::period_series_column`].
    fn period_series_table(&self, grain: Grain, from: &str, to: &str) -> String;

    /// The column of the period starts of [`Self::period_series_table`], read through
    /// [`Self::series_period`].
    fn period_series_column(&self) -> String;

    /// The candidate periods of each row whose day is `day` (E4-8.5).
    fn to_date_series(&self, grains: ToDateGrains, day: &str) -> ToDateSeries;

    /// A period start of a series, `start`, as a date.
    fn series_period(&self, start: &str) -> String;

    /// The first day of the canonical period `period` (CAT-5.1), a text value.
    fn first_day_of_period(&self, period: &str) -> String;

    /// The last day of the canonical period `period` (CAT-5.1), a text value.
    fn last_day_of_period(&self, period: &str) -> String;

    /// The day of the time value `value` of `logical_type` (POP-3.5), in the query time zone
    /// that `writer` binds; `None` for a type without a day.
    fn day_of(
        &self,
        writer: &mut ExpressionWriter<'_, '_>,
        value: &str,
        logical_type: &LogicalType,
    ) -> Option<String>;

    /// The date `start` as a value of `logical_type`: the date, or the midnight that starts
    /// it in the query time zone that `writer` binds (E6-4.10); `None` for a type the dialect
    /// cannot write it as.
    fn start_of_day(
        &self,
        writer: &mut ExpressionWriter<'_, '_>,
        start: &str,
        logical_type: &LogicalType,
    ) -> Option<String>;
}

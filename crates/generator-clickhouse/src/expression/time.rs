//! `date_trunc` in the query time zone (E6-7.6).

use menura_contracts::types::common::LogicalType;
use menura_model::expression::{DateUnit, Expression};

use super::Writer;
use crate::types::digits;
use menura_generator::{GenerateError, InvariantViolation};

impl Writer<'_, '_, '_> {
    /// `x` truncated to `unit` in the query time zone (E6-7.6, E6-4.10). A date is truncated
    /// with the `ClickHouse` truncation function of its grain, ISO weeks starting on Monday
    /// (`toMonday`), and read as a `Date32` again. A timestamp with time zone is read in the
    /// query time zone, the zone passed to every call, truncated there, and converted back to
    /// UTC: a grain of a day or more gives the local midnight of the first day of the period.
    pub(super) fn date_trunc(
        &mut self,
        unit: DateUnit,
        operand: &Expression,
    ) -> Result<String, GenerateError> {
        let operand_type = self.type_of(operand)?;
        let value = self.operand(operand)?;
        match operand_type {
            LogicalType::Date => Ok(truncated_date(unit, &value)),
            LogicalType::Timestamp {
                precision,
                with_time_zone: true,
            } => {
                let zone = self.time_zone();
                let start = match day_truncation(unit) {
                    Some(function) => {
                        format!(
                            "toDateTime64({function}({value}, {zone}), {}, {zone})",
                            digits(precision)
                        )
                    }
                    None => format!("{}({value}, {zone})", time_truncation(unit)),
                };
                Ok(format!("toTimeZone({start}, 'UTC')"))
            }
            _ => Err(self.error(InvariantViolation::UntypedOperand)),
        }
    }
}

/// A date truncated to `unit`, as a `Date32`: a unit of a day or less leaves it as it is.
fn truncated_date(unit: DateUnit, value: &str) -> String {
    match day_truncation(unit) {
        Some(function) if unit != DateUnit::Day => format!("toDate32({function}({value}))"),
        _ => value.to_owned(),
    }
}

/// The `ClickHouse` function that gives the first day of the period of `unit`, a unit of a
/// day or more, as a date (E6-7.6): `toMonday` for ISO weeks.
fn day_truncation(unit: DateUnit) -> Option<&'static str> {
    match unit {
        DateUnit::Year => Some("toStartOfYear"),
        DateUnit::Quarter => Some("toStartOfQuarter"),
        DateUnit::Month => Some("toStartOfMonth"),
        DateUnit::Week => Some("toMonday"),
        DateUnit::Day => Some("toDate32"),
        DateUnit::Hour | DateUnit::Minute | DateUnit::Second => None,
    }
}

/// The `ClickHouse` function that truncates a timestamp to a unit of less than a day.
fn time_truncation(unit: DateUnit) -> &'static str {
    match unit {
        DateUnit::Hour => "toStartOfHour",
        DateUnit::Minute => "toStartOfMinute",
        _ => "toStartOfSecond",
    }
}

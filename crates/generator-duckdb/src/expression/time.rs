//! `date_trunc` in the query time zone (E6-5.2).

use menura_contracts::types::common::LogicalType;
use menura_model::expression::{DateUnit, Expression};

use super::Writer;
use menura_generator::{GenerateError, InvariantViolation};

impl Writer<'_, '_, '_> {
    /// `date_trunc('<grain>', x)` in the query time zone (E6-5.2, E6-4.10): a date is cast back
    /// to `DATE`; a timestamp with time zone is converted to the query time zone, truncated and
    /// converted back with `AT TIME ZONE`, the time zone a bound parameter.
    pub(super) fn date_trunc(
        &mut self,
        unit: DateUnit,
        operand: &Expression,
    ) -> Result<String, GenerateError> {
        let operand_type = self.type_of(operand)?;
        let value = self.operand(operand)?;
        let grain = unit_name(unit);
        match operand_type {
            LogicalType::Date => Ok(format!("CAST(date_trunc('{grain}', {value}) AS DATE)")),
            LogicalType::Timestamp {
                with_time_zone: true,
                ..
            } => {
                let zone = self.time_zone();
                Ok(format!(
                    "date_trunc('{grain}', {value} AT TIME ZONE {zone}) AT TIME ZONE {zone}"
                ))
            }
            LogicalType::Timestamp { .. } => Ok(format!("date_trunc('{grain}', {value})")),
            _ => Err(self.error(InvariantViolation::UntypedOperand)),
        }
    }
}

/// The grain name of `unit`, a literal from a closed set (E6-4.11).
fn unit_name(unit: DateUnit) -> &'static str {
    match unit {
        DateUnit::Year => "year",
        DateUnit::Quarter => "quarter",
        DateUnit::Month => "month",
        DateUnit::Week => "week",
        DateUnit::Day => "day",
        DateUnit::Hour => "hour",
        DateUnit::Minute => "minute",
        DateUnit::Second => "second",
    }
}

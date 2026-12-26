//! The reference time of a query as an instant in UTC, encoded as CON-4 requires for a
//! `timestamp with time zone` parameter.

use menura_model::calendar::Day;
use menura_model::expression::{TimeOfDay, TimestampValue};
use menura_representations::time::ReferenceTime;

use menura_generator::timestamp_text;

const MINUTES_PER_DAY: i64 = 24 * 60;

/// `reference` converted to UTC, as `YYYY-MM-DDTHH:MM:SS[.fraction]Z`, or `None` when the UTC
/// date falls outside the years 0001–9999 (E1 rejects such a reference time, QRY-2).
#[expect(
    clippy::arithmetic_side_effects,
    reason = "the minute of a day is below 1440 and an offset is below 24 hours, so these i64 \
              sums stay within a few thousand"
)]
pub(crate) fn utc_text(reference: &ReferenceTime) -> Option<String> {
    let local = &reference.local;
    let minutes = i64::from(local.time.hour()) * 60 + i64::from(local.time.minute())
        - i64::from(reference.offset.minutes());
    let day_shift = minutes.div_euclid(MINUTES_PER_DAY);
    let minute_of_day = minutes.rem_euclid(MINUTES_PER_DAY);
    let date = Day::of_date(local.date).plus(day_shift)?.date()?;
    let time = TimeOfDay::new(
        u8::try_from(minute_of_day / 60).ok()?,
        u8::try_from(minute_of_day % 60).ok()?,
        local.time.second(),
        local.time.fraction_digits(),
    )?;
    Some(format!(
        "{}Z",
        timestamp_text(&TimestampValue { date, time })
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use menura_model::expression::DateValue;
    use menura_representations::time::UtcOffset;

    fn reference(date: (u16, u8, u8), time: (u8, u8), offset: i16) -> ReferenceTime {
        ReferenceTime {
            local: TimestampValue {
                date: DateValue::new(date.0, date.1, date.2).unwrap(),
                time: TimeOfDay::new(time.0, time.1, 5, "25").unwrap(),
            },
            offset: UtcOffset::from_minutes(offset).unwrap(),
        }
    }

    #[test]
    fn a_west_offset_can_move_to_the_next_day() {
        let text = utc_text(&reference((2026, 12, 31), (23, 30), -240));
        assert_eq!(text.as_deref(), Some("2027-01-01T03:30:05.25Z"));
    }

    #[test]
    fn an_east_offset_can_move_to_the_previous_day() {
        let text = utc_text(&reference((2024, 3, 1), (0, 15), 330));
        assert_eq!(text.as_deref(), Some("2024-02-29T18:45:05.25Z"));
    }

    #[test]
    fn a_date_before_year_one_is_none() {
        assert_eq!(utc_text(&reference((1, 1, 1), (0, 0), 60)), None);
    }
}

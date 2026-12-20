//! The messages of `menura` on standard error: from 1.6.0 each one is a JSON Lines record, the
//! platform's log format (ARC-5.4, C6 DLV-7.4).

use std::time::{SystemTime, UNIX_EPOCH};

use jiff::{SignedDuration, Timestamp};
use serde_json::Value;

/// The one level `menura` writes: every message on standard error is an error (ARC-5.4).
const LEVEL: &str = "error";

/// The record of `message` at `timestamp`: one JSON object on one line,
/// `{"timestamp": <UTC time in RFC 3339 with a "Z" suffix>, "level": "error", "message": ...}`,
/// ending with a line feed (ARC-5.4).
pub(super) fn record(timestamp: Timestamp, message: &str) -> String {
    let timestamp = Value::String(timestamp.to_string());
    let level = Value::String(LEVEL.to_owned());
    let message = Value::String(message.to_owned());
    format!("{{\"timestamp\":{timestamp},\"level\":{level},\"message\":{message}}}\n")
}

/// The current time of the system clock. A clock outside the range of [`Timestamp`] (before
/// the year -9999 or after 9999) gives the Unix epoch, since a message is never dropped for
/// its time.
pub(super) fn now() -> Timestamp {
    let since_epoch = match SystemTime::now().duration_since(UNIX_EPOCH) {
        Ok(after) => SignedDuration::try_from(after).ok(),
        Err(before) => SignedDuration::try_from(before.duration())
            .ok()
            .and_then(SignedDuration::checked_neg),
    };
    since_epoch
        .and_then(|duration| Timestamp::from_duration(duration).ok())
        .unwrap_or(Timestamp::UNIX_EPOCH)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arc_5_4_a_record_is_one_json_object_on_one_line() {
        let timestamp = Timestamp::new(1_797_724_800, 0).unwrap();
        assert_eq!(
            record(timestamp, "menura: cannot read `a\nb`"),
            "{\"timestamp\":\"2026-12-20T00:00:00Z\",\"level\":\"error\",\
             \"message\":\"menura: cannot read `a\\nb`\"}\n"
        );
    }

    #[test]
    fn arc_5_4_a_record_keeps_the_fraction_of_a_second() {
        let timestamp = Timestamp::new(0, 500_000_000).unwrap();
        assert!(record(timestamp, "x").starts_with("{\"timestamp\":\"1970-01-01T00:00:00.5Z\""));
    }
}

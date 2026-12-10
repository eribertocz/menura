//! Reading one `window` value: its keys and values (WIN-8.1.1) and its time dimension, read as
//! CTX-5.1.2 states.

use std::num::NonZeroU64;

use menura_contracts::types::common::Grain;
use serde_json::{Map, Value as Json};

use crate::extensions::additivity::{FieldReference, GRAINS, field_reference};
use crate::extensions::context::{Frame, Window};
use crate::extensions::diagnostic::ExtensionCode;
use crate::extensions::problems::Problems;

const BASE: &str = "base";
const TIME_DIMENSION: &str = "time_dimension";
const TYPE: &str = "type";
const PERIODS: &str = "periods";
const GRAIN: &str = "grain";

/// The window types of WIN-2.3, with the keys each lists besides `base`, `time_dimension` and
/// `type`.
const TYPES: [(&str, FrameType, &[&str]); 2] = [
    ("cumulative", FrameType::Cumulative, &[]),
    ("trailing", FrameType::Trailing, &[PERIODS, GRAIN]),
];

/// The keys every window type lists (WIN-2).
const COMMON_KEYS: [&str; 3] = [BASE, TIME_DIMENSION, TYPE];

/// The values of `type`, before their keys are read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FrameType {
    Cumulative,
    Trailing,
}

/// The value of `base` as written and the window of one `window` value, or `None` when
/// `problems` records anything wrong with it.
pub(super) fn read_window(value: &Json, problems: &mut Problems) -> Option<(String, Window)> {
    let Json::Object(members) = value else {
        problems.push(wrong_value("`window`", value, "an object"));
        return None;
    };
    let base = required(members, BASE, problems).and_then(|value| text(value, BASE, problems));
    let time_dimension = required(members, TIME_DIMENSION, problems)
        .and_then(|value| time_dimension(value, problems));
    let found = required(members, TYPE, problems).and_then(|value| {
        let found = TYPES.iter().find(|(name, ..)| value.as_str() == Some(name));
        if found.is_none() {
            problems.push(wrong_value("`type`", value, "`cumulative` or `trailing`"));
        }
        found
    });
    let Some((name, frame_type, keys)) = found else {
        undefined_keys(members, problems);
        return None;
    };
    for key in members.keys() {
        if !COMMON_KEYS.contains(&key.as_str()) && !keys.contains(&key.as_str()) {
            let message = format!("the window type `{name}` has no key `{key}`");
            problems.push((ExtensionCode::UnknownKey, message));
        }
    }
    let frame = match frame_type {
        FrameType::Cumulative => Some(Frame::Cumulative),
        FrameType::Trailing => trailing(members, problems),
    };
    Some((
        base?,
        Window {
            time_dimension: time_dimension?,
            frame: frame?,
        },
    ))
}

/// `E0C-02` for every key of `window` that no window type defines (E0C-2.4).
fn undefined_keys(members: &Map<String, Json>, problems: &mut Problems) {
    for key in members.keys() {
        let defined = COMMON_KEYS.contains(&key.as_str())
            || TYPES.iter().any(|(.., keys)| keys.contains(&key.as_str()));
        if !defined {
            let message = format!("no window type defines the key `{key}`");
            problems.push((ExtensionCode::UnknownKey, message));
        }
    }
}

/// The keys `periods` and `grain` of a `trailing` window.
fn trailing(members: &Map<String, Json>, problems: &mut Problems) -> Option<Frame> {
    let periods = required(members, PERIODS, problems).and_then(|value| periods(value, problems));
    let grain = required(members, GRAIN, problems).and_then(|value| grain(value, problems));
    Some(Frame::Trailing {
        periods: periods?,
        grain: grain?,
    })
}

/// The value of the key `key` of `window`, recording its absence as `E0C-03`.
fn required<'value>(
    members: &'value Map<String, Json>,
    key: &str,
    problems: &mut Problems,
) -> Option<&'value Json> {
    let value = members.get(key);
    if value.is_none() {
        problems.push((
            ExtensionCode::WrongValue,
            format!("`window` requires `{key}`"),
        ));
    }
    value
}

/// A string value of `key`, recording any other value as `E0C-03`.
fn text(value: &Json, key: &str, problems: &mut Problems) -> Option<String> {
    let found = value.as_str().map(str::to_owned);
    if found.is_none() {
        problems.push(wrong_value(&format!("`{key}`"), value, "a string"));
    }
    found
}

/// `time_dimension`: a field reference `dataset.field`, read as CTX-5.1.2 states.
fn time_dimension(value: &Json, problems: &mut Problems) -> Option<FieldReference> {
    let reference = value.as_str().and_then(field_reference);
    if reference.is_none() {
        problems.push(wrong_value(
            "`time_dimension`",
            value,
            "a field reference `dataset.field`",
        ));
    }
    reference
}

/// `periods`: a number (`E0C-03`) that is a positive integer (`E0C-76`).
fn periods(value: &Json, problems: &mut Problems) -> Option<NonZeroU64> {
    let Json::Number(number) = value else {
        problems.push(wrong_value("`periods`", value, "a number"));
        return None;
    };
    let periods = number.as_u64().and_then(NonZeroU64::new);
    if periods.is_none() {
        let message = format!("`periods` is {number}, not a positive integer");
        problems.push((ExtensionCode::WindowPeriods, message));
    }
    periods
}

/// `grain`: `day`, `week`, `month`, `quarter` or `year`.
fn grain(value: &Json, problems: &mut Problems) -> Option<Grain> {
    let found = GRAINS
        .iter()
        .find(|(name, _)| value.as_str() == Some(name))
        .map(|(_, grain)| *grain);
    if found.is_none() {
        let expected = "`day`, `week`, `month`, `quarter` or `year`";
        problems.push(wrong_value("`grain`", value, expected));
    }
    found
}

/// The `E0C-03` problem of `what`, whose value `value` is not `expected`.
fn wrong_value(what: &str, value: &Json, expected: &str) -> (ExtensionCode, String) {
    (
        ExtensionCode::WrongValue,
        format!("{what} is {value}, not {expected}"),
    )
}

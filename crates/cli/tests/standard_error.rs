//! ARC-5.4: from 1.6.0 each message on standard error is one JSON Lines record
//! `{"timestamp", "level": "error", "message"}` ending with a line feed.

#![cfg(test)]
#![expect(
    clippy::disallowed_types,
    reason = "A2: the test runs the command-line wrapper as a process"
)]

use std::process::{Command, Output};

use serde_json::Value;

fn run(arguments: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_menura"))
        .args(arguments)
        .output()
        .unwrap()
}

/// Whether `text` is a UTC time in RFC 3339 with a `Z` suffix, such as
/// `2026-12-20T10:11:12Z` or `2026-12-20T10:11:12.5Z`.
fn is_utc_rfc_3339(text: &str) -> bool {
    let bytes = text.as_bytes();
    let digits = |range: std::ops::Range<usize>| {
        bytes
            .get(range)
            .is_some_and(|part| part.iter().all(u8::is_ascii_digit))
    };
    let fraction = text.get(19..text.len().saturating_sub(1)).unwrap_or("x");
    bytes.len() >= 20
        && digits(0..4)
        && bytes[4] == b'-'
        && digits(5..7)
        && bytes[7] == b'-'
        && digits(8..10)
        && bytes[10] == b'T'
        && digits(11..13)
        && bytes[13] == b':'
        && digits(14..16)
        && bytes[16] == b':'
        && digits(17..19)
        && text.ends_with('Z')
        && (fraction.is_empty()
            || (fraction.len() > 1
                && fraction.starts_with('.')
                && fraction[1..].bytes().all(|byte| byte.is_ascii_digit())))
}

#[test]
fn arc_5_4_each_standard_error_message_is_one_json_lines_record() {
    let lines: [&[&str]; 4] = [
        &[],
        &["unknown-command"],
        &["validate", "--model", "model.yaml"],
        &[
            "validate",
            "--model",
            "no-such-model.yaml",
            "--catalog-schema",
            "no-such-schema.json",
        ],
    ];
    for line in lines {
        let output = run(line);
        assert_eq!(output.status.code(), Some(2), "{line:?}: {output:?}");
        assert!(output.stdout.is_empty(), "{line:?}");
        let text = String::from_utf8(output.stderr).unwrap();
        assert!(text.ends_with('\n'), "{line:?}: {text}");
        let records: Vec<&str> = text.lines().collect();
        assert_eq!(records.len(), 1, "{line:?}: {text}");
        let record: Value = serde_json::from_str(records[0]).unwrap();
        let object = record.as_object().unwrap();
        let keys: Vec<&str> = object.keys().map(String::as_str).collect();
        assert_eq!(keys, ["level", "message", "timestamp"], "{line:?}");
        assert_eq!(record["level"], "error", "{line:?}");
        assert!(
            record["message"]
                .as_str()
                .is_some_and(|message| !message.is_empty())
        );
        let timestamp = record["timestamp"].as_str().unwrap();
        assert!(is_utc_rfc_3339(timestamp), "{timestamp}");
    }
}

#[test]
fn arc_5_4_the_record_message_is_the_message_text() {
    let output = run(&["unknown-command"]);
    let text = String::from_utf8(output.stderr).unwrap();
    let record: Value = serde_json::from_str(text.trim_end()).unwrap();
    let message = record["message"].as_str().unwrap();
    assert!(message.starts_with("menura: "), "{message}");
    assert!(message.contains("usage: menura validate"), "{message}");
}

//! ARC-6.6: a malformed or oversized line is answered with `-32700` and the session goes on.

use std::io::Cursor;

use serde_json::{Value, json};

use crate::session::serve_lines;

const PING: &[u8] = br#"{"jsonrpc": "2.0", "id": 1, "method": "ping"}"#;

/// The answers to `input`, parsed, with lines bounded to `maximum` bytes.
fn answers(input: &[u8], maximum: usize) -> Vec<Value> {
    let mut output = Vec::new();
    serve_lines(&mut Cursor::new(input), &mut output, maximum).expect("the session runs");
    String::from_utf8(output)
        .expect("the answers are UTF-8")
        .lines()
        .map(|line| serde_json::from_str(line).expect("an answer is JSON"))
        .collect()
}

fn parse_error() -> Value {
    json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": "Parse error"}})
}

fn ping_answer() -> Value {
    json!({"jsonrpc": "2.0", "id": 1, "result": {}})
}

#[test]
fn arc_6_6_a_line_that_is_not_utf8_is_32700_and_the_session_goes_on() {
    let input = [b"{\"id\": \xff}\n".as_slice(), PING, b"\n"].concat();
    assert_eq!(answers(&input, 1024), vec![parse_error(), ping_answer()]);
}

#[test]
fn arc_6_6_a_line_of_malformed_json_is_32700_and_the_session_goes_on() {
    let input = [b"{\"jsonrpc\": \n".as_slice(), PING, b"\n"].concat();
    assert_eq!(answers(&input, 1024), vec![parse_error(), ping_answer()]);
}

#[test]
fn arc_6_6_a_line_longer_than_the_bound_is_32700_and_the_session_goes_on() {
    let long = vec![b' '; 100];
    let input = [long.as_slice(), b"\n", PING, b"\n"].concat();
    assert_eq!(answers(&input, 99), vec![parse_error(), ping_answer()]);
    assert_eq!(answers(&input, 100), vec![ping_answer()]);
}

#[test]
fn arc_6_6_a_last_line_without_line_feed_is_read() {
    assert_eq!(answers(PING, 1024), vec![ping_answer()]);
    let crlf = [PING, b"\r\n"].concat();
    assert_eq!(answers(&crlf, 1024), vec![ping_answer()]);
}

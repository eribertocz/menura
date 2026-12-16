//! ARC-6.6: a malformed input line never ends the session of the `menura-mcp` binary.

#![cfg(test)]
#![expect(
    clippy::disallowed_types,
    reason = "ARC-6.1: the test runs the server as a process over standard input and output"
)]

use std::io::Write;
use std::process::{Command, Stdio};

use serde_json::{Value, json};

/// 64 MiB, the longest line the server reads.
const MAXIMUM_LINE_BYTES: usize = 64 * 1024 * 1024;

/// The answers of the binary to `input`, written in chunks, parsed.
fn answers_of_the_binary(input: &[&[u8]]) -> Vec<Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_menura-mcp"))
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    for chunk in input {
        stdin.write_all(chunk).unwrap();
    }
    drop(stdin);
    let output = child.wait_with_output().unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout)
        .unwrap()
        .lines()
        .map(|line| serde_json::from_str(line).unwrap())
        .collect()
}

fn ping(id: u32) -> Vec<u8> {
    format!(
        "{}\n",
        json!({"jsonrpc": "2.0", "id": id, "method": "ping"})
    )
    .into_bytes()
}

fn parse_error() -> Value {
    json!({"jsonrpc": "2.0", "id": null, "error": {"code": -32700, "message": "Parse error"}})
}

fn pong(id: u32) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": {}})
}

#[test]
fn arc_6_6_invalid_utf8_and_malformed_json_are_32700_and_the_next_request_is_answered() {
    let answers = answers_of_the_binary(&[
        b"{\"jsonrpc\": \"2.0\", \"id\": \"\xc3\x28\"}\n",
        &ping(1),
        b"{\"jsonrpc\": \"2.0\", \"id\": 2,\n",
        &ping(3),
    ]);
    assert_eq!(
        answers,
        vec![parse_error(), pong(1), parse_error(), pong(3)]
    );
}

#[test]
fn arc_6_6_a_line_longer_than_64_mib_is_32700_and_the_next_request_is_answered() {
    let chunk = vec![b' '; 1024 * 1024];
    let mut input: Vec<&[u8]> = vec![chunk.as_slice(); MAXIMUM_LINE_BYTES / chunk.len()];
    input.push(b"x\n");
    let first = ping(1);
    input.push(&first);
    assert_eq!(answers_of_the_binary(&input), vec![parse_error(), pong(1)]);
}

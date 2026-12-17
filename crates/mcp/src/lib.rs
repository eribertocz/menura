#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]

mod arguments;
mod call;
mod rpc;
mod session;
mod tools;

use std::io::{self, BufRead, Write};

/// The answer to `line`, one JSON-RPC message of MCP revision `2025-06-18`, as one line of
/// JSON; `None` for a notification or a response, which are not answered (ARC-6.6).
///
/// Every message is answered on its own: the answer never depends on earlier messages.
///
/// ```
/// let answer = menura_mcp::answer(r#"{"jsonrpc": "2.0", "id": 1, "method": "ping"}"#);
/// assert_eq!(answer.as_deref(), Some(r#"{"id":1,"jsonrpc":"2.0","result":{}}"#));
/// assert_eq!(menura_mcp::answer(r#"{"jsonrpc": "2.0", "method": "notifications/initialized"}"#), None);
/// ```
#[must_use]
pub fn answer(line: &str) -> Option<String> {
    rpc::answer(line)
}

/// Answers every line of `input`, one JSON-RPC message each, until it ends, and writes each
/// answer to `output` as one line ending with a line feed (ARC-6.6, PLT-1.4).
///
/// A malformed line never ends the session: a line that is not valid UTF-8 or not JSON is
/// answered with the JSON-RPC error `-32700` and `id` `null`, and so is a line longer than
/// 64 MiB, whose bytes are discarded up to the next line feed without being kept. A blank line
/// is skipped.
///
/// # Errors
///
/// An error reading `input` or writing `output`.
///
/// ```
/// let mut output = Vec::new();
/// let input = b"\xff\n{\"jsonrpc\": \"2.0\", \"id\": 1, \"method\": \"ping\"}\n";
/// menura_mcp::serve(&mut &input[..], &mut output).unwrap();
/// let text = String::from_utf8(output).unwrap();
/// assert_eq!(text.lines().count(), 2);
/// assert!(text.starts_with(r#"{"error":{"code":-32700"#));
/// ```
pub fn serve(input: &mut impl BufRead, output: &mut impl Write) -> io::Result<()> {
    session::serve_lines(input, output, session::MAXIMUM_LINE_BYTES)
}

#[cfg(test)]
mod documentation_tests;
#[cfg(test)]
mod session_tests;

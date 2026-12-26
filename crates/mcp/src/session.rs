//! The session over a byte stream: one JSON-RPC message per line, each answered on its own
//! line (ARC-6.6). A malformed line never ends the session: a line that is not valid UTF-8, or
//! longer than [`MAXIMUM_LINE_BYTES`], is answered with `-32700` and the next line is read.

use std::io::{self, BufRead, Write};

use crate::rpc;

/// The longest line read, in bytes without its line feed: 64 MiB (ARC-6.6).
pub(crate) const MAXIMUM_LINE_BYTES: usize = 64 * 1024 * 1024;

/// A line of input.
enum Line {
    /// The bytes of a line no longer than the bound, without its line feed.
    Read,
    /// A line longer than the bound, discarded up to its line feed.
    TooLong,
    /// The input ended.
    End,
}

/// Answers every line of `input` until it ends, writing each answer to `output` as one line.
pub(crate) fn serve_lines(
    input: &mut impl BufRead,
    output: &mut impl Write,
    maximum: usize,
) -> io::Result<()> {
    let mut bytes = Vec::new();
    loop {
        let answer = match read_line(input, &mut bytes, maximum)? {
            Line::End => return Ok(()),
            Line::TooLong => Some(rpc::parse_error()),
            Line::Read => match std::str::from_utf8(&bytes) {
                Err(_) => Some(rpc::parse_error()),
                Ok(line) if line.trim().is_empty() => None,
                Ok(line) => rpc::answer(line),
            },
        };
        if let Some(answer) = answer {
            output.write_all(answer.as_bytes())?;
            output.write_all(b"\n")?;
            output.flush()?;
        }
    }
}

/// Reads the next line into `bytes`, without its line feed and a carriage return before it.
/// A line longer than `maximum` bytes is not kept: its bytes are discarded as they are read,
/// up to its line feed.
fn read_line(input: &mut impl BufRead, bytes: &mut Vec<u8>, maximum: usize) -> io::Result<Line> {
    bytes.clear();
    let mut too_long = false;
    let mut read_any = false;
    loop {
        let available = input.fill_buf()?;
        if available.is_empty() {
            break;
        }
        read_any = true;
        let line_end = available.iter().position(|&byte| byte == b'\n');
        let ends_line = line_end.is_some();
        let chunk = line_end
            .and_then(|index| available.get(..index))
            .unwrap_or(available);
        if !too_long && bytes.len().saturating_add(chunk.len()) > maximum {
            too_long = true;
            *bytes = Vec::new();
        }
        if !too_long {
            bytes.extend_from_slice(chunk);
        }
        let consumed = chunk.len().saturating_add(usize::from(ends_line));
        input.consume(consumed);
        if ends_line {
            break;
        }
    }
    if too_long {
        return Ok(Line::TooLong);
    }
    if !read_any {
        return Ok(Line::End);
    }
    if bytes.last() == Some(&b'\r') {
        bytes.pop();
    }
    Ok(Line::Read)
}

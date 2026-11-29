//! Splits the text of an `ost` script into its commands, each with the lines before it and its
//! expected output, as the `ost` manual (`ost/docs/ost.md`, "File format") defines them (CS-4.4).

/// One command of a script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ScriptCommand {
    /// The line on which the command starts, counted from 1.
    pub line: usize,
    /// The blank and comment lines between the previous command's output and this command.
    pub preceding: Vec<String>,
    /// The command text, up to and without its terminating `;`.
    pub body: String,
    /// The expected output that follows the command.
    pub output: Vec<OutputPart>,
}

/// One part of the expected output of a command.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum OutputPart {
    /// A value, `> …`, with the lines of any raw string it contains.
    Value(String),
    /// An error, `> error: …`: the text after `error: `.
    Error(String),
    /// A line of a table, starting with `+` or `|`.
    TableLine(String),
}

/// Why a script cannot be read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct MalformedScript {
    /// The line of the problem, counted from 1.
    pub line: usize,
    /// What the problem is.
    pub message: String,
}

impl MalformedScript {
    fn new(line: usize, message: impl Into<String>) -> Self {
        Self {
            line,
            message: message.into(),
        }
    }
}

/// The commands of the script `text`.
///
/// # Errors
///
/// Returns a [`MalformedScript`] for a tab, a carriage return or a trailing space, an output line
/// that follows no command, a `)` without its `(`, or a construct still open at the end.
pub(crate) fn split_commands(text: &str) -> Result<Vec<ScriptCommand>, MalformedScript> {
    let lines: Vec<&str> = text.split('\n').collect();
    check_whitespace(&lines)?;
    let mut commands = Vec::new();
    let mut preceding = Vec::new();
    let mut index = 0;
    while index < lines.len() {
        let line = lines[index];
        if line.trim().is_empty() || line.starts_with('#') {
            preceding.push(line.to_owned());
            index += 1;
            continue;
        }
        if is_output_line(line) {
            return Err(MalformedScript::new(
                index + 1,
                "an output line follows no command",
            ));
        }
        let (body, end) = command_body(&lines, index)?;
        let (output, next) = command_output(&lines, end + 1)?;
        commands.push(ScriptCommand {
            line: index + 1,
            preceding: std::mem::take(&mut preceding),
            body,
            output,
        });
        index = next;
    }
    Ok(commands)
}

fn check_whitespace(lines: &[&str]) -> Result<(), MalformedScript> {
    for (index, line) in lines.iter().enumerate() {
        if line.contains('\t') {
            return Err(MalformedScript::new(index + 1, "tab"));
        }
        if line.contains('\r') {
            return Err(MalformedScript::new(index + 1, "carriage return"));
        }
        if line.ends_with(' ') {
            return Err(MalformedScript::new(index + 1, "trailing space"));
        }
    }
    Ok(())
}

fn is_output_line(line: &str) -> bool {
    line.starts_with('+') || line.starts_with('|') || line.starts_with('>')
}

/// The open constructs of the command scanner, innermost last.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Construct {
    Parenthesis,
    Quoted(char),
    Escaped,
    Dollar(String),
    BlockComment,
    Raw(String),
}

/// The body of the command that starts on line `start`, and the index of the line on which it
/// ends.
fn command_body(lines: &[&str], start: usize) -> Result<(String, usize), MalformedScript> {
    let mut open: Vec<Construct> = Vec::new();
    let mut body = String::new();
    for (index, line) in lines.iter().enumerate().skip(start) {
        if let Some(column) = scan_line(line, &mut open, index + 1)? {
            body.push_str(&line[..column]);
            return Ok((body, index));
        }
        body.push_str(line);
        body.push('\n');
    }
    Err(MalformedScript::new(
        start + 1,
        format!("unterminated command (open {open:?})"),
    ))
}

/// Scans one line of a command with the constructs `open` at its start. Returns the byte column
/// of the terminating `;`, when the line ends the command.
fn scan_line(
    line: &str,
    open: &mut Vec<Construct>,
    line_number: usize,
) -> Result<Option<usize>, MalformedScript> {
    let mut position = 0;
    while position < line.len() {
        position = match open.last() {
            None | Some(Construct::Parenthesis) => match scan_code(line, position, open.is_empty())
            {
                CodeStep::Terminator => return Ok(Some(position)),
                CodeStep::LineComment => return Ok(None),
                CodeStep::Open(construct, length) => {
                    open.push(construct);
                    position + length
                }
                CodeStep::Close => {
                    if open.pop() != Some(Construct::Parenthesis) {
                        return Err(MalformedScript::new(line_number, "a `)` has no `(`"));
                    }
                    position + 1
                }
                CodeStep::Next(next) => next,
            },
            Some(construct) => scan_inside(line, position, construct.clone(), open),
        };
    }
    Ok(None)
}

/// What the scanner finds outside every quoted construct.
enum CodeStep {
    /// The `;` that ends the command.
    Terminator,
    /// A `--` comment, to the end of the line.
    LineComment,
    /// A construct opens, written with this many bytes.
    Open(Construct, usize),
    /// A `)`.
    Close,
    /// Nothing; scanning goes on at this byte.
    Next(usize),
}

/// One step of the scanner outside every quoted construct, at byte `position`; `outermost` says
/// whether no parenthesis is open.
fn scan_code(line: &str, position: usize, outermost: bool) -> CodeStep {
    let rest = &line[position..];
    let previous_is_word = line[..position]
        .chars()
        .next_back()
        .is_some_and(|character| character.is_alphanumeric() || character == '_');
    if rest.starts_with(';') && outermost && rest[1..].trim_start_matches(' ').is_empty() {
        return CodeStep::Terminator;
    }
    if rest.starts_with("--") {
        return CodeStep::LineComment;
    }
    if rest.starts_with("/*") {
        return CodeStep::Open(Construct::BlockComment, 2);
    }
    if !previous_is_word && (rest.starts_with("E'") || rest.starts_with("e'")) {
        return CodeStep::Open(Construct::Escaped, 2);
    }
    if let Some(tag) = dollar_tag(rest).filter(|_| !previous_is_word) {
        let length = tag.len();
        return CodeStep::Open(Construct::Dollar(tag), length);
    }
    if let Some(tag) = raw_opening(rest) {
        let length = tag.len() + 2;
        return CodeStep::Open(Construct::Raw(tag), length);
    }
    match rest.chars().next() {
        Some(character @ ('\'' | '"')) => CodeStep::Open(Construct::Quoted(character), 1),
        Some('(') => CodeStep::Open(Construct::Parenthesis, 1),
        Some(')') => CodeStep::Close,
        Some(character) => CodeStep::Next(position + character.len_utf8()),
        None => CodeStep::Next(position + 1),
    }
}

/// One step inside the quoted construct `construct`, at byte `position`; closes it when it ends.
fn scan_inside(
    line: &str,
    position: usize,
    construct: Construct,
    open: &mut Vec<Construct>,
) -> usize {
    let rest = &line[position..];
    let close = |open: &mut Vec<Construct>, length: usize| {
        open.pop();
        position + length
    };
    let next = position + rest.chars().next().map_or(1, char::len_utf8);
    match construct {
        Construct::Quoted(quote) if rest.starts_with(quote) => {
            if rest[1..].starts_with(quote) {
                position + 2
            } else {
                close(open, 1)
            }
        }
        Construct::Escaped if rest.starts_with('\\') => {
            next + rest[1..].chars().next().map_or(0, char::len_utf8)
        }
        Construct::Escaped if rest.starts_with("''") => position + 2,
        Construct::Escaped if rest.starts_with('\'') => close(open, 1),
        Construct::Dollar(tag) if rest.starts_with(tag.as_str()) => close(open, tag.len()),
        Construct::BlockComment if rest.starts_with("*/") => close(open, 2),
        Construct::Raw(tag) if rest.starts_with(&raw_closing(&tag)) => close(open, tag.len() + 2),
        _ => next,
    }
}

/// The opening `$$` or `$tag$` at the start of `text`.
fn dollar_tag(text: &str) -> Option<String> {
    let inner = text.strip_prefix('$')?;
    let end = inner.find('$')?;
    let tag = &inner[..end];
    let valid = tag.is_empty()
        || (tag.starts_with(|character: char| character.is_ascii_alphabetic() || character == '_')
            && tag
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || character == '_'));
    valid.then(|| format!("${tag}$"))
}

/// The tag of the raw-string fence `{tag|` at the start of `text` (`ost/docs/ost.md`, "Raw
/// strings"): letters `a` to `z` and underscores.
pub(crate) fn raw_opening(text: &str) -> Option<String> {
    let inner = text.strip_prefix('{')?;
    let end = inner.find('|')?;
    let tag = &inner[..end];
    tag.chars()
        .all(|character| character.is_ascii_lowercase() || character == '_')
        .then(|| tag.to_owned())
}

/// The closing fence of a raw string whose tag is `tag`.
pub(crate) fn raw_closing(tag: &str) -> String {
    format!("|{tag}}}")
}

/// The expected output that starts at line `start`, and the index of the line after it.
fn command_output(
    lines: &[&str],
    start: usize,
) -> Result<(Vec<OutputPart>, usize), MalformedScript> {
    let mut output = Vec::new();
    let mut index = start;
    while index < lines.len() && is_output_line(lines[index]) {
        let line = lines[index];
        if let Some(message) = line.strip_prefix("> error: ") {
            output.push(OutputPart::Error(message.to_owned()));
        } else if let Some(value) = line.strip_prefix('>') {
            let (text, last) = value_lines(lines, index, value.trim_start())?;
            output.push(OutputPart::Value(text));
            index = last;
        } else {
            output.push(OutputPart::TableLine(line.to_owned()));
        }
        index += 1;
    }
    Ok((output, index))
}

/// The text of the value that starts on line `start` as `value`, with the lines of a raw string
/// it opens, and the index of its last line.
fn value_lines(
    lines: &[&str],
    start: usize,
    value: &str,
) -> Result<(String, usize), MalformedScript> {
    let Some(tag) = raw_opening(value) else {
        return Ok((value.to_owned(), start));
    };
    let closing = raw_closing(&tag);
    let mut text = value.to_owned();
    if value[tag.len() + 2..].contains(&closing) {
        return Ok((text, start));
    }
    for (index, line) in lines.iter().enumerate().skip(start + 1) {
        text.push('\n');
        text.push_str(line);
        if line.contains(&closing) {
            return Ok((text, index));
        }
    }
    Err(MalformedScript::new(start + 1, "unterminated raw string"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCRIPT: &str = "# A case.\nconnect(\"retail\");\n\n# ---\n# a01. Title\nexecuteLower(\"m\", {\n  \"dimensions\": [\"c.region\"],\n  \"filter\": \"c.region <> 'EAST;'\"\n});\n> {_|\nSELECT 1;\n|_} : string\n+---+\n| a |\n+---+\n| 1 |\n+---+\n\n# End\n";

    #[test]
    fn cs_4_4_splits_commands_with_their_comments_and_output() {
        let commands = split_commands(SCRIPT).unwrap();
        assert_eq!(commands.len(), 2);
        assert_eq!(commands[0].body, "connect(\"retail\")");
        assert_eq!(commands[0].preceding, ["# A case."]);
        assert!(commands[0].output.is_empty());
        assert_eq!(commands[1].line, 6);
        assert_eq!(commands[1].preceding, ["", "# ---", "# a01. Title"]);
        assert!(commands[1].body.starts_with("executeLower(\"m\", {\n"));
        assert!(commands[1].body.ends_with("})"));
        assert_eq!(
            commands[1].output,
            [
                OutputPart::Value("{_|\nSELECT 1;\n|_} : string".to_owned()),
                OutputPart::TableLine("+---+".to_owned()),
                OutputPart::TableLine("| a |".to_owned()),
                OutputPart::TableLine("+---+".to_owned()),
                OutputPart::TableLine("| 1 |".to_owned()),
                OutputPart::TableLine("+---+".to_owned()),
            ]
        );
    }

    #[test]
    fn cs_4_4_a_semicolon_inside_text_comments_or_parentheses_does_not_end_a_command() {
        let text = "executeExpand(\n  SELECT ';' AS a, \"b;\" -- c;\n  FROM (SELECT 1;\n) x /* ; */);\n> error: E_X: m\n";
        let commands = split_commands(text).unwrap();
        assert_eq!(commands.len(), 1);
        assert_eq!(commands[0].output, [OutputPart::Error("E_X: m".to_owned())]);
    }

    #[test]
    fn cs_4_4_a_script_with_trailing_space_or_unbalanced_parentheses_is_malformed() {
        assert_eq!(split_commands("connect(\"a\"); \n").unwrap_err().line, 1);
        assert!(split_commands("connect(\"a\"));\n").is_err());
        assert!(split_commands("connect(\"a\";\n").is_err());
        assert!(split_commands("| a |\n").is_err());
    }

    #[test]
    fn cs_4_4_reads_dollar_quotes_escape_strings_and_raw_strings() {
        let text = "executeExpand(SELECT $$;\n$$, E'\\';', {|;\n|} AS x);\n";
        let commands = split_commands(text).unwrap();
        assert_eq!(commands.len(), 1);
        assert_eq!(raw_opening("{_a|x"), Some("_a".to_owned()));
        assert_eq!(raw_opening("{\"a\": 1}"), None);
    }
}

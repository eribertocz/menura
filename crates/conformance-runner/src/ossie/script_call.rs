//! Reads the command of an `ost` script as one of the function calls the runner supports
//! (CS-4.4), with its arguments as the `ost` manual (`ost/docs/ost.md`, "Arguments") writes them.

use crate::ossie::script_text::{raw_closing, raw_opening};

/// A supported command of a script.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum ScriptCall {
    /// `connect("<fixture>")`.
    Connect(String),
    /// `set("<property>", <literal>)`.
    Set {
        /// The property name.
        property: String,
        /// The literal, as written.
        value: String,
    },
    /// `modelFile("<name>", "<path>")`.
    ModelFile {
        /// The name the scripts refer to the model by.
        name: String,
        /// The path of the model document, relative to the suite's folder.
        path: String,
    },
    /// `modelInline("<name>", {_| <document> |_})`.
    ModelInline {
        /// The name the scripts refer to the model by.
        name: String,
        /// The model document, the text between the fences of the raw string.
        document: String,
    },
    /// `executeLower("<name>", <query>)`: a Layer 3 case.
    ExecuteLower {
        /// The name of the model.
        model: String,
        /// The text of the wide-table query.
        query: String,
    },
    /// `executeJson("<name>", <query>)`: a Layer 3 case under the JSON result binding.
    ExecuteJson {
        /// The name of the model.
        model: String,
        /// The text of the wide-table query.
        query: String,
    },
    /// `executeExpand(<sql>)`: a Layer 2 case.
    ExecuteExpand(String),
    /// `skip("<reason>")`.
    Skip(String),
    /// A SQL command: a command that is not a function call, run on `DuckDB` without the
    /// compiler as setup for the cases after it. The text, without its terminating `;`.
    Sql(String),
}

/// The kinds of argument of the supported functions.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Text,
    Literal,
    Query,
    Raw,
}

/// The command `body` as a supported call, or as a SQL command when it is not a function call:
/// a name, then `(`, the arguments and `)` at the end of the command.
///
/// # Errors
///
/// Returns why the command is not a supported call: another function, or arguments of the wrong
/// number or kind.
pub(crate) fn parse_call(body: &str) -> Result<ScriptCall, String> {
    let name_length = body
        .find(|character: char| !(character.is_ascii_alphanumeric() || character == '_'))
        .unwrap_or(body.len());
    let name = &body[..name_length];
    let after_name = body[name_length..].trim_start_matches([' ', '\n']);
    let arguments = after_name
        .strip_prefix('(')
        .and_then(|rest| rest.strip_suffix(')'))
        .filter(|_| !name.is_empty());
    let Some(arguments) = arguments else {
        return Ok(ScriptCall::Sql(body.to_owned()));
    };
    let kinds: &[Kind] = match name {
        "connect" | "skip" => &[Kind::Text],
        "set" => &[Kind::Text, Kind::Literal],
        "modelFile" => &[Kind::Text, Kind::Text],
        "modelInline" => &[Kind::Text, Kind::Raw],
        "executeLower" | "executeJson" => &[Kind::Text, Kind::Query],
        "executeExpand" => &[Kind::Query],
        _ => return Err(format!("the runner does not support the command `{name}`")),
    };
    let values = split_arguments(arguments, kinds).map_err(|reason| format!("{name}: {reason}"))?;
    Ok(call_of(name, values))
}

/// The call `name` with the arguments `values`, whose number `split_arguments` checked.
fn call_of(name: &str, values: Vec<String>) -> ScriptCall {
    let mut values = values.into_iter();
    let mut next = || values.next().unwrap_or_default();
    match name {
        "connect" => ScriptCall::Connect(next()),
        "set" => ScriptCall::Set {
            property: next(),
            value: next(),
        },
        "modelFile" => ScriptCall::ModelFile {
            name: next(),
            path: next(),
        },
        "modelInline" => ScriptCall::ModelInline {
            name: next(),
            document: next(),
        },
        "executeLower" => ScriptCall::ExecuteLower {
            model: next(),
            query: next(),
        },
        "executeJson" => ScriptCall::ExecuteJson {
            model: next(),
            query: next(),
        },
        "executeExpand" => ScriptCall::ExecuteExpand(next()),
        _ => ScriptCall::Skip(next()),
    }
}

/// The arguments of `text`, one per kind of `kinds`.
fn split_arguments(text: &str, kinds: &[Kind]) -> Result<Vec<String>, String> {
    let mut values = Vec::new();
    let mut rest = text;
    for (index, kind) in kinds.iter().enumerate() {
        let last = index + 1 == kinds.len();
        rest = rest.trim_start_matches([' ', '\n']);
        let (value, after) = match kind {
            Kind::Query => (rest.trim_end_matches([' ', '\n']).to_owned(), ""),
            Kind::Text => text_argument(rest)?,
            Kind::Literal => literal_argument(rest),
            Kind::Raw => raw_argument(rest)?,
        };
        if value.is_empty() && *kind != Kind::Text {
            return Err(format!("argument {} is empty", index + 1));
        }
        values.push(value);
        let after = after.trim_start_matches([' ', '\n']);
        rest = if last {
            if !after.is_empty() {
                return Err(format!("it takes {} arguments", kinds.len()));
            }
            after
        } else {
            after
                .strip_prefix(',')
                .ok_or_else(|| format!("it takes {} arguments", kinds.len()))?
        };
    }
    Ok(values)
}

/// A string argument `"..."`, in which `""` is a quote, and the text after it.
fn text_argument(text: &str) -> Result<(String, &str), String> {
    let inner = text
        .strip_prefix('"')
        .ok_or_else(|| "a string argument must start with `\"`".to_owned())?;
    let mut value = String::new();
    let mut characters = inner.char_indices().peekable();
    while let Some((index, character)) = characters.next() {
        if character != '"' {
            value.push(character);
        } else if characters.peek().is_some_and(|(_, next)| *next == '"') {
            value.push('"');
            characters.next();
        } else {
            return Ok((value, &inner[index + 1..]));
        }
    }
    Err("a string argument is not closed".to_owned())
}

/// A raw-string argument `{tag| … |tag}` (`ost/docs/ost.md`, "Raw strings"): the text between
/// its fences, unchanged, and the text after it.
fn raw_argument(text: &str) -> Result<(String, &str), String> {
    let tag =
        raw_opening(text).ok_or_else(|| "a raw-string argument must start with `{`".to_owned())?;
    let inner = &text[tag.len() + 2..];
    let end = inner
        .find(&raw_closing(&tag))
        .ok_or_else(|| "a raw-string argument is not closed".to_owned())?;
    Ok((inner[..end].to_owned(), &inner[end + tag.len() + 2..]))
}

/// A literal argument: the text up to the next `,`.
fn literal_argument(text: &str) -> (String, &str) {
    let end = text.find(',').unwrap_or(text.len());
    (
        text[..end].trim_end_matches([' ', '\n']).to_owned(),
        &text[end..],
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cs_4_4_reads_the_setup_commands() {
        assert_eq!(
            parse_call("connect(\"retail\")"),
            Ok(ScriptCall::Connect("retail".to_owned()))
        );
        assert_eq!(
            parse_call("set(\"doubleDigits\", 2)"),
            Ok(ScriptCall::Set {
                property: "doubleDigits".to_owned(),
                value: "2".to_owned()
            })
        );
        assert_eq!(
            parse_call("modelFile(\"m\", \"retail/retail_model.ossie.yaml\")"),
            Ok(ScriptCall::ModelFile {
                name: "m".to_owned(),
                path: "retail/retail_model.ossie.yaml".to_owned()
            })
        );
        assert_eq!(
            parse_call("skip(\"say \"\"why\"\"\")"),
            Ok(ScriptCall::Skip("say \"why\"".to_owned()))
        );
    }

    #[test]
    fn cs_4_4_reads_model_inline_with_the_document_between_its_fences() {
        assert_eq!(
            parse_call("modelInline(\"m\", {_|\nname: m\ndatasets: []\n|_})"),
            Ok(ScriptCall::ModelInline {
                name: "m".to_owned(),
                document: "\nname: m\ndatasets: []\n".to_owned()
            })
        );
        assert!(parse_call("modelInline(\"m\", \"name: m\")").is_err());
        assert!(parse_call("modelInline(\"m\", {_|name: m)").is_err());
        assert!(parse_call("modelInline(\"m\", {_|name: m|_}, 1)").is_err());
    }

    #[test]
    fn cs_4_4_reads_the_query_of_a_case_without_surrounding_spaces_and_line_breaks() {
        assert_eq!(
            parse_call("executeLower(\"m\", {\n  \"metrics\": [\"o.n\"]\n}\n)"),
            Ok(ScriptCall::ExecuteLower {
                model: "m".to_owned(),
                query: "{\n  \"metrics\": [\"o.n\"]\n}".to_owned()
            })
        );
        assert_eq!(
            parse_call("executeExpand(\n  SELECT a, b\n  FROM m.d)"),
            Ok(ScriptCall::ExecuteExpand(
                "SELECT a, b\n  FROM m.d".to_owned()
            ))
        );
    }

    #[test]
    fn cs_4_4_reads_execute_json_as_a_layer_3_case() {
        assert_eq!(
            parse_call("executeJson(\"m\", {\n  \"metrics\": [\"o.n\"]\n})"),
            Ok(ScriptCall::ExecuteJson {
                model: "m".to_owned(),
                query: "{\n  \"metrics\": [\"o.n\"]\n}".to_owned()
            })
        );
        assert!(parse_call("executeJson({})").is_err());
    }

    #[test]
    fn cs_4_4_a_command_that_is_not_a_function_call_is_a_sql_command() {
        for body in [
            "select * from emp",
            "SELECT d.dname,\n       SUM(e.sal) AS sum_sal\nFROM scott.emp AS e",
            "SELECT (1) + 2",
            "(SELECT 1)",
        ] {
            assert_eq!(
                parse_call(body),
                Ok(ScriptCall::Sql(body.to_owned())),
                "{body}"
            );
        }
    }

    #[test]
    fn cs_4_4_any_other_command_cannot_be_read() {
        assert!(parse_call("query(select 1)").is_err());
        assert!(parse_call("connect(\"a\", \"b\")").is_err());
        assert!(parse_call("connect(a)").is_err());
        assert!(parse_call("modelFile(\"a\")").is_err());
    }
}

//! Reads the cases of an `ost` script (CS-4.4): each `executeLower`, `executeJson` or
//! `executeExpand` with the
//! setup commands before it, SQL commands included, its case id when the script has several
//! cases, and its expected result.

use std::collections::BTreeSet;

use menura_contracts::types::common::ResultBinding;
use serde_json::Value;

use crate::ossie::case_id::case_ids;
use crate::ossie::expected::{ExpectedError, ExpectedResult, expected_result};
use crate::ossie::relation_models::relation_models;
use crate::ossie::script_call::{ScriptCall, parse_call};
use crate::ossie::script_text::{ScriptCommand, split_commands};

/// The only property, and value, a script may set (CS-4.4).
const DOUBLE_DIGITS: (&str, &str) = ("doubleDigits", "2");

/// The question of a case.
#[derive(Debug, Clone, PartialEq)]
pub enum Question {
    /// A Layer 3 case: the wide-table query, the second argument of `executeLower` (the SQL
    /// result binding) or `executeJson` (the JSON result binding).
    WideTable {
        /// The wide-table query.
        query: Value,
        /// The result binding it is compiled with (QRY-8).
        binding: ResultBinding,
    },
    /// A Layer 2 case: the query text, the argument of `executeExpand` (CS-4.6).
    Sql(String),
}

/// Where the model of a case is written (CS-4.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModelSource {
    /// `modelFile`: the path of the model document, relative to the suite's folder.
    File(String),
    /// `modelInline`: the model document itself, as written between its fences.
    Inline(String),
}

/// One case of a script, with the setup that precedes it.
#[derive(Debug, Clone, PartialEq)]
pub struct ScriptCase {
    /// The case id, for a script with several cases: from its comment, or its position, from 1,
    /// when no case of the script has a case id in its comment.
    pub id: Option<String>,
    /// The line of the case's command, counted from 1.
    pub line: usize,
    /// The fixture of the last `connect`, if any.
    pub fixture: Option<String>,
    /// The model the case reads, or why a Layer 2 case has none: its relations name no model,
    /// more than one, or one not loaded before it (CS-4.4, "Relations"). Such a case does not
    /// pass.
    pub model: Result<ModelSource, String>,
    /// The SQL commands between the last `connect` before the case and the case, in script
    /// order, without their terminating `;`. The runner executes them on `DuckDB`, without the
    /// compiler, after the fixture of that `connect`; their expected output is ignored.
    pub setup_sql: Vec<String>,
    /// The query of the case.
    pub question: Question,
    /// What the case expects.
    pub expected: ExpectedResult,
}

/// The setup in effect at a point of a script.
#[derive(Default)]
struct Setup {
    fixture: Option<String>,
    models: Vec<(String, ModelSource)>,
    /// The SQL commands since the last `connect`, which forgets the earlier ones with the
    /// connection they ran on, as `ost` does.
    sql_commands: Vec<String>,
}

/// The cases of the script `text`.
///
/// # Errors
///
/// Returns why the script cannot be read: it is malformed, has a command other than those of
/// CS-4.4 or `set` of another property or value, names a model it does not load, has a case
/// without a single expected table or error, or has several cases of which some have a case id
/// and others not, one with more than one, or two with the same id.
pub(crate) fn script_cases(text: &str) -> Result<Vec<ScriptCase>, String> {
    let commands = split_commands(text)
        .map_err(|problem| format!("line {}: {}", problem.line, problem.message))?;
    let mut setup = Setup::default();
    let mut cases = Vec::new();
    for (index, command) in commands.iter().enumerate() {
        let located = |reason: String| format!("line {}: {reason}", command.line);
        match parse_call(&command.body).map_err(located)? {
            ScriptCall::Connect(fixture) => {
                setup = Setup {
                    fixture: Some(fixture),
                    ..Setup::default()
                };
            }
            ScriptCall::Set { property, value } => {
                if (property.as_str(), value.as_str()) != DOUBLE_DIGITS {
                    return Err(located(format!(
                        "`set(\"{property}\", {value})` is not supported"
                    )));
                }
            }
            ScriptCall::ModelFile { name, path } => {
                setup.models.push((name, ModelSource::File(path)));
            }
            ScriptCall::ModelInline { name, document } => {
                setup.models.push((name, ModelSource::Inline(document)));
            }
            ScriptCall::Skip(_) => {}
            ScriptCall::Sql(sql) => setup.sql_commands.push(sql),
            ScriptCall::ExecuteLower { model, query } => {
                let model = Ok(named_model(&setup, &model).map_err(located)?);
                let question = wide_table(&query, ResultBinding::Sql).map_err(located)?;
                cases.push(new_case(command, index, &setup, model, question)?);
            }
            ScriptCall::ExecuteJson { model, query } => {
                let model = Ok(named_model(&setup, &model).map_err(located)?);
                let question = wide_table(&query, ResultBinding::Json).map_err(located)?;
                cases.push(new_case(command, index, &setup, model, question)?);
            }
            ScriptCall::ExecuteExpand(sql) => {
                let model = relations_model(&setup, &sql);
                cases.push(new_case(command, index, &setup, model, Question::Sql(sql))?);
            }
        }
    }
    assign_case_ids(&commands, &mut cases)?;
    Ok(cases.into_iter().map(|(case, _)| case).collect())
}

/// One case of a script as the runner reads it: its case id, and the case, or why its script
/// cannot be read (CS-4.4).
#[derive(Debug, Clone, PartialEq)]
pub struct CaseReading {
    /// The case id, for a script with several cases.
    pub id: Option<String>,
    /// The case, or why its script cannot be read.
    pub case: Result<ScriptCase, String>,
}

/// Every case of the script `text`. When the script cannot be read, each of its cases, as far as
/// its commands show them, carries the reason, so that each of them fails (CS-4.4).
pub(crate) fn read_script(text: &str) -> Vec<CaseReading> {
    match script_cases(text) {
        Ok(cases) => cases
            .into_iter()
            .map(|case| CaseReading {
                id: case.id.clone(),
                case: Ok(case),
            })
            .collect(),
        Err(reason) => unreadable_identities(text)
            .into_iter()
            .map(|id| CaseReading {
                id,
                case: Err(reason.clone()),
            })
            .collect(),
    }
}

/// The Layer 3 question of the query text `query`, compiled with `binding`.
fn wide_table(query: &str, binding: ResultBinding) -> Result<Question, String> {
    let query =
        serde_json::from_str(query).map_err(|error| format!("the query is not JSON: {error}"))?;
    Ok(Question::WideTable { query, binding })
}

fn new_case(
    command: &ScriptCommand,
    index: usize,
    setup: &Setup,
    model: Result<ModelSource, String>,
    question: Question,
) -> Result<(ScriptCase, usize), String> {
    let error_reading = match question {
        Question::WideTable {
            binding: ResultBinding::Json,
            ..
        } => ExpectedError::FirstCodeOrJson,
        Question::WideTable { .. } => ExpectedError::FirstCode,
        Question::Sql(_) => ExpectedError::AnyRejection,
    };
    let expected = expected_result(&command.output, error_reading)
        .map_err(|reason| format!("line {}: {reason}", command.line))?;
    let case = ScriptCase {
        id: None,
        line: command.line,
        fixture: setup.fixture.clone(),
        model,
        setup_sql: setup.sql_commands.clone(),
        question,
        expected,
    };
    Ok((case, index))
}

/// The model that `modelFile` or `modelInline` loaded as `name`, the last one if several did.
fn named_model(setup: &Setup, name: &str) -> Result<ModelSource, String> {
    setup
        .models
        .iter()
        .rev()
        .find(|(model, _)| model == name)
        .map(|(_, source)| source.clone())
        .ok_or_else(|| {
            format!("no `modelFile` or `modelInline` loads the model `{name}` before the case")
        })
}

/// The model a Layer 2 case of the query `sql` reads: the one its relations name, among those
/// loaded before it (CS-4.4, "Relations").
fn relations_model(setup: &Setup, sql: &str) -> Result<ModelSource, String> {
    let names = relation_models(sql);
    let mut names = names.iter();
    match (names.next(), names.next()) {
        (Some(name), None) => named_model(setup, name),
        (None, _) => Err("the relations of the case name no model".to_owned()),
        (Some(first), Some(second)) => Err(format!(
            "the relations of the case name more than one model: `{first}` and `{second}`"
        )),
    }
}

/// Gives each case of a script with several cases its case id.
fn assign_case_ids(
    commands: &[ScriptCommand],
    cases: &mut [(ScriptCase, usize)],
) -> Result<(), String> {
    let indices: Vec<usize> = cases.iter().map(|(_, index)| *index).collect();
    let ids = identities(commands, &indices)?;
    for ((case, _), id) in cases.iter_mut().zip(ids) {
        case.id = id;
    }
    Ok(())
}

/// The case ids of the cases whose commands are at `indices`: none for a script with one case;
/// otherwise the one case id of each, from the comment lines between the previous command other
/// than `skip` and the case's command, or, when no case has one, the position of each, from 1.
fn identities(
    commands: &[ScriptCommand],
    indices: &[usize],
) -> Result<Vec<Option<String>>, String> {
    if indices.len() < 2 {
        return Ok(vec![None; indices.len()]);
    }
    let found: Vec<Vec<String>> = indices
        .iter()
        .map(|index| case_ids(&lines_before(commands, *index)))
        .collect();
    if found.iter().all(Vec::is_empty) {
        return Ok((1..=indices.len())
            .map(|position| Some(position.to_string()))
            .collect());
    }
    let mut seen = BTreeSet::new();
    let mut ids = Vec::new();
    for (index, found) in indices.iter().zip(found) {
        let line = commands[*index].line;
        let [id] = found.as_slice() else {
            return Err(format!(
                "line {line}: some cases of the script have a case id, and this one has {}",
                found.len()
            ));
        };
        if !seen.insert(id.clone()) {
            return Err(format!("line {line}: the case id {id} is repeated"));
        }
        ids.push(Some(id.clone()));
    }
    Ok(ids)
}

/// The case ids of a script that cannot be read, as far as its commands show them: one entry,
/// `None`, when its commands or their ids cannot be told apart.
fn unreadable_identities(text: &str) -> Vec<Option<String>> {
    let Ok(commands) = split_commands(text) else {
        return vec![None];
    };
    let indices: Vec<usize> = commands
        .iter()
        .enumerate()
        .filter(|(_, command)| {
            matches!(
                parse_call(&command.body),
                Ok(ScriptCall::ExecuteLower { .. }
                    | ScriptCall::ExecuteJson { .. }
                    | ScriptCall::ExecuteExpand(_))
            )
        })
        .map(|(index, _)| index)
        .collect();
    match identities(&commands, &indices) {
        Ok(ids) if !ids.is_empty() => ids,
        _ => vec![None],
    }
}

/// The blank and comment lines between the previous command other than `skip` and the command
/// at `index`, in order.
fn lines_before(commands: &[ScriptCommand], index: usize) -> Vec<String> {
    let mut first = index;
    while first > 0
        && matches!(
            parse_call(&commands[first - 1].body),
            Ok(ScriptCall::Skip(_))
        )
    {
        first -= 1;
    }
    commands[first..=index]
        .iter()
        .flat_map(|command| command.preceding.iter().cloned())
        .collect()
}

#[cfg(test)]
mod tests;

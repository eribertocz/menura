//! Reads the cases of an `ost` script (CS-4.4): each `executeLower` or `executeExpand` with the
//! setup commands before it, SQL commands included, its case id when the script has several
//! cases, and its expected result.

use std::collections::BTreeSet;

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
    /// A Layer 3 case: the wide-table query, the second argument of `executeLower`.
    WideTable(Value),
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
                let query = serde_json::from_str(&query)
                    .map_err(|error| located(format!("the query is not JSON: {error}")))?;
                let question = Question::WideTable(query);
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

fn new_case(
    command: &ScriptCommand,
    index: usize,
    setup: &Setup,
    model: Result<ModelSource, String>,
    question: Question,
) -> Result<(ScriptCase, usize), String> {
    let error_reading = match question {
        Question::WideTable(_) => ExpectedError::FirstCode,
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
                Ok(ScriptCall::ExecuteLower { .. } | ScriptCall::ExecuteExpand(_))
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
mod tests {
    use serde_json::json;

    use super::*;
    use crate::ossie::expected::ExpectedTable;

    const SETUP: &str = "connect(\"scott\");\nset(\"doubleDigits\", 2);\nmodelFile(\"scott_model\", \"scott/scott_model.ossie.yaml\");\n";

    const TABLE: &str = "+---+\n| n |\n+---+\n| 1 |\n+---+\n";

    #[test]
    fn cs_4_4_a_script_with_one_case_has_no_case_id() {
        let text = format!(
            "{SETUP}\n# ---\n# A1. Total\nexecuteExpand(\n  SELECT AGG(n) AS n\n  FROM scott_model.emp);\n> {{_|\nSELECT 1\n|_}} : string\n{TABLE}"
        );
        let cases = script_cases(&text).unwrap();
        assert_eq!(
            cases,
            [ScriptCase {
                id: None,
                line: 7,
                fixture: Some("scott".to_owned()),
                model: Ok(ModelSource::File("scott/scott_model.ossie.yaml".to_owned())),
                setup_sql: Vec::new(),
                question: Question::Sql("SELECT AGG(n) AS n\n  FROM scott_model.emp".to_owned()),
                expected: ExpectedResult::Table(ExpectedTable {
                    columns: vec!["n".to_owned()],
                    rows: vec![vec![Some("1".to_owned())]],
                }),
            }]
        );
    }

    #[test]
    fn cs_4_4_each_case_of_a_script_with_several_cases_has_its_id() {
        let text = format!(
            "{SETUP}# ---\n# B8. One\nexecuteExpand(SELECT 1);\n{TABLE}\n# ---\n# B8a. Two\nskip(\"gap\");\nexecuteExpand(SELECT 2);\n> error: E_X: y\n"
        );
        let cases = script_cases(&text).unwrap();
        let ids: Vec<_> = cases.iter().map(|case| case.id.as_deref()).collect();
        assert_eq!(ids, [Some("B8"), Some("B8a")]);
        assert_eq!(cases[1].expected, ExpectedResult::Rejection);
    }

    #[test]
    fn cs_4_4_a_layer_3_case_reads_its_query_as_json() {
        let text = "connect(\"retail\");\nmodelFile(\"m\", \"retail/m.yaml\");\nexecuteLower(\"m\", {\n  \"metrics\": [\"o.n\"]\n});\n> error: E_NO_PATH: x\n";
        let cases = script_cases(text).unwrap();
        assert_eq!(
            cases[0].question,
            Question::WideTable(json!({"metrics": ["o.n"]}))
        );
        assert_eq!(
            cases[0].model,
            Ok(ModelSource::File("retail/m.yaml".to_owned()))
        );
        assert_eq!(
            cases[0].expected,
            ExpectedResult::Error("E_NO_PATH".to_owned())
        );
    }

    #[test]
    fn cs_4_4_model_inline_loads_the_document_written_in_the_script() {
        let text = format!(
            "connect(\"scott\");\nmodelInline(\"m\", {{_|\nname: m\n|_}});\nexecuteExpand(SELECT 1 FROM m.d);\n{TABLE}"
        );
        let cases = script_cases(&text).unwrap();
        assert_eq!(
            cases[0].model,
            Ok(ModelSource::Inline("\nname: m\n".to_owned()))
        );
        let layer_3 =
            "modelInline(\"m\", {_|\nname: m\n|_});\nexecuteLower(\"m\", {});\n> error: E_X: y\n";
        let cases = script_cases(layer_3).unwrap();
        assert_eq!(
            cases[0].model,
            Ok(ModelSource::Inline("\nname: m\n".to_owned()))
        );
    }

    #[test]
    fn cs_4_4_a_layer_2_case_reads_the_model_its_relations_name() {
        let text = format!(
            "modelFile(\"a\", \"a.yaml\");\nexecuteExpand(SELECT 1 FROM b.d);\n{TABLE}modelInline(\"b\", {{_|\nname: b\n|_}});\nexecuteExpand(SELECT 1 FROM a.d);\n{TABLE}executeExpand(SELECT 1 FROM b.d);\n{TABLE}executeExpand(SELECT 1 FROM a.d JOIN b.e ON TRUE);\n{TABLE}executeExpand(SELECT 1);\n{TABLE}"
        );
        let cases = script_cases(&text).unwrap();
        assert_eq!(cases.len(), 5);
        assert!(cases[0].model.is_err(), "b is not loaded before the case");
        assert_eq!(cases[1].model, Ok(ModelSource::File("a.yaml".to_owned())));
        assert_eq!(
            cases[2].model,
            Ok(ModelSource::Inline("\nname: b\n".to_owned()))
        );
        assert!(cases[3].model.is_err(), "the relations name two models");
        assert!(cases[4].model.is_err(), "the relations name no model");
    }

    #[test]
    fn cs_4_4_the_cases_of_a_script_without_case_ids_are_keyed_by_position() {
        let text = format!(
            "{SETUP}# ---\n# Monday is 1.\nexecuteExpand(SELECT 1);\n{TABLE}\nexecuteExpand(SELECT 2);\n{TABLE}skip(\"gap\");\nexecuteExpand(SELECT 3);\n> error: no\n"
        );
        let cases = script_cases(&text).unwrap();
        let ids: Vec<_> = cases.iter().map(|case| case.id.as_deref()).collect();
        assert_eq!(ids, [Some("1"), Some("2"), Some("3")]);
        let unreadable = format!("{text}query(SELECT 4);\n");
        let ids: Vec<_> = read_script(&unreadable)
            .into_iter()
            .map(|reading| reading.id)
            .collect();
        assert_eq!(
            ids,
            [
                Some("1".to_owned()),
                Some("2".to_owned()),
                Some("3".to_owned())
            ]
        );
    }

    #[test]
    fn cs_4_4_a_script_where_only_some_cases_have_a_case_id_cannot_be_read() {
        let text = format!(
            "{SETUP}# ---\n# B1. One\nexecuteExpand(SELECT 1);\n{TABLE}\nexecuteExpand(SELECT 2);\n{TABLE}"
        );
        assert!(script_cases(&text).is_err());
        let readings = read_script(&text);
        assert_eq!(readings.len(), 1);
        assert_eq!(readings[0].id, None);
        assert!(readings[0].case.is_err());
    }

    #[test]
    fn cs_4_4_a_layer_2_expected_error_without_a_code_is_any_rejection() {
        let text = format!(
            "{SETUP}executeExpand(\n  SELECT AGG(sum_sal) AS sum_sal\n  FROM scott_model);\n> error: cannot evaluate AGG(sum_sal)\n"
        );
        let cases = script_cases(&text).unwrap();
        assert_eq!(cases[0].expected, ExpectedResult::Rejection);
    }

    #[test]
    fn cs_4_4_a_sql_command_is_setup_of_every_later_case_and_its_output_is_ignored() {
        let text = format!(
            "{SETUP}# ---\n# B1. One\nexecuteExpand(SELECT 1);\n{TABLE}\n# A note.\nCREATE TABLE scott.t AS\nSELECT 1 AS n;\n{TABLE}SELECT * FROM scott.t;\n> 1\n# ---\n# B1a. Two\nexecuteExpand(SELECT 2);\n{TABLE}"
        );
        let cases = script_cases(&text).unwrap();
        let ids: Vec<_> = cases.iter().map(|case| case.id.as_deref()).collect();
        assert_eq!(ids, [Some("B1"), Some("B1a")]);
        assert!(cases[0].setup_sql.is_empty());
        assert_eq!(
            cases[1].setup_sql,
            [
                "CREATE TABLE scott.t AS\nSELECT 1 AS n".to_owned(),
                "SELECT * FROM scott.t".to_owned(),
            ]
        );
        assert_eq!(cases[1].fixture.as_deref(), Some("scott"));
    }

    #[test]
    fn cs_4_4_a_sql_command_runs_after_the_connect_before_it_and_connect_forgets_it() {
        let text = format!(
            "SELECT 0;\n{SETUP}CREATE TABLE scott.t (n INTEGER);\n# ---\n# A1. One\nexecuteExpand(SELECT 1);\n{TABLE}SELECT 2;\nconnect(\"retail\");\nmodelFile(\"m\", \"retail/m.yaml\");\nSELECT 3;\n# ---\n# A2. Two\nexecuteLower(\"m\", {{}});\n> error: E_X: y\n"
        );
        let cases = script_cases(&text).unwrap();
        assert_eq!(cases.len(), 2);
        assert_eq!(
            cases[0].setup_sql,
            ["CREATE TABLE scott.t (n INTEGER)".to_owned()]
        );
        assert_eq!(cases[1].fixture.as_deref(), Some("retail"));
        assert_eq!(cases[1].setup_sql, ["SELECT 3".to_owned()]);
    }

    #[test]
    fn cs_4_4_a_sql_command_after_the_only_case_leaves_it_readable() {
        let text = format!("{SETUP}executeExpand(SELECT 1);\n{TABLE}\nSELECT 2;\n{TABLE}");
        let readings = read_script(&text);
        assert_eq!(readings.len(), 1);
        assert_eq!(readings[0].id, None);
        assert!(readings[0].case.as_ref().unwrap().setup_sql.is_empty());
    }

    #[test]
    fn cs_4_4_a_script_that_cannot_be_read_gives_no_case() {
        let unsupported = format!("{SETUP}query(SELECT 1);\n{TABLE}");
        assert!(script_cases(&unsupported).is_err());
        let other_digits = "set(\"doubleDigits\", 3);\n";
        assert!(script_cases(other_digits).is_err());
        let unknown_model = "executeLower(\"m\", {});\n> error: E: x\n";
        assert!(script_cases(unknown_model).is_err());
        let same_id = format!(
            "{SETUP}# ---\n# B1. a\nexecuteExpand(SELECT 1);\n{TABLE}# ---\n# B1. b\nexecuteExpand(SELECT 2);\n{TABLE}"
        );
        assert!(script_cases(&same_id).is_err());
        let no_expected = format!("{SETUP}executeExpand(SELECT 1);\n");
        assert!(script_cases(&no_expected).is_err());
    }

    #[test]
    fn cs_4_4_each_case_of_a_script_that_cannot_be_read_fails() {
        let text = format!(
            "{SETUP}# ---\n# B8. One\nexecuteExpand(SELECT 1);\n{TABLE}query(SELECT 2);\n{TABLE}# ---\n# B8a. Two\nexecuteExpand(SELECT 3);\n{TABLE}"
        );
        let readings = read_script(&text);
        let ids: Vec<_> = readings
            .iter()
            .map(|reading| reading.id.as_deref())
            .collect();
        assert_eq!(ids, [Some("B8"), Some("B8a")]);
        assert!(readings.iter().all(|reading| reading.case.is_err()));
        let one = format!("{SETUP}executeExpand(SELECT 1);\n{TABLE}query(SELECT 2);\n");
        let readings = read_script(&one);
        assert_eq!(readings.len(), 1);
        assert_eq!(readings[0].id, None);
        assert!(
            read_script("executeExpand(;\n")
                .iter()
                .all(|r| r.id.is_none())
        );
    }
}

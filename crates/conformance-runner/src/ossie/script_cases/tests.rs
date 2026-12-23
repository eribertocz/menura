//! Unit tests of the reading of script cases (CS-4.4).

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
        Question::WideTable {
            query: json!({"metrics": ["o.n"]}),
            binding: ResultBinding::Sql
        }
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

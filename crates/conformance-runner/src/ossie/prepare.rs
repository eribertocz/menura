//! Prepares one Apache Ossie case as CS-4.4 and CS-4.6 say: the fixture of its `connect` loaded
//! into a fresh database, then the SQL commands before it executed, the model of its
//! `modelFile` or `modelInline`, the catalog read from the created tables, the query wrapped in an envelope, and
//! the expected result.

use std::path::{Path, PathBuf};

use duckdb::Connection;
use menura_contracts::types::audit_record::{LoadOptions, OssieFormat};
use menura_contracts::types::common::ResultBinding;
use serde_json::{Value, json};

use crate::database::prepare_database;
use crate::error::{RunnerError, RunnerErrorKind};
use crate::fixture::{ModelFixture, read_text};
use crate::load_options::DEFAULT_NAMESPACE;
use crate::ossie::created_tables::{CreatedRelation, read_created_tables};
use crate::ossie::expected::ExpectedResult;
use crate::ossie::script_cases::{ModelSource, Question, ScriptCase};

/// Everything the compiler needs to run a case, and what the case expects.
#[derive(Debug, Clone, PartialEq)]
pub struct PreparedCase {
    /// The Apache Ossie model document, as read from its YAML text.
    pub model: Value,
    /// The text of the model file, or the document of `modelInline`, which the compiler loads
    /// unchanged (CS-3.1, CS-4.4).
    pub model_text: String,
    /// `ossie_format: development` and `grant_authenticated_to_all: true` (CS-4.4).
    pub load_options: LoadOptions,
    /// The tables the fixture created, from which the catalog schema is built (CS-4.4).
    pub created_tables: Vec<CreatedRelation>,
    /// The query envelope (CS-4.4, CS-4.6).
    pub query: Value,
    /// The result binding the query is compiled with: `json` for `executeJson`, `sql`
    /// otherwise (CS-4.4, QRY-8).
    pub result_binding: ResultBinding,
    /// The runner security context (CS-4.5).
    pub security_context: Value,
    /// The expected table or first error code.
    pub expected: ExpectedResult,
}

/// Prepares `case`, read from a script of the suite folder `suite_directory`, with the model
/// `model` it reads, in a fresh database, with the runner security context `security_context`, and returns the database with
/// the fixture loaded, on which the case runs.
///
/// # Errors
///
/// Returns a [`RunnerError`] when the fixture script or the model file cannot be read, the model
/// cannot be parsed, or the database cannot be prepared.
pub fn prepare_case(
    case: &ScriptCase,
    model: &ModelSource,
    suite_directory: &Path,
    security_context: &Value,
) -> Result<(PreparedCase, Connection), RunnerError> {
    let (model_text, model_path) = model_text(model, suite_directory)?;
    let model = parse_model(&model_text, &model_path)?;
    let fixture = ModelFixture {
        sources: dataset_sources(&model),
        data_script: data_script(case.fixture.as_deref(), suite_directory)?,
    };
    let database_error =
        |error| RunnerError::new(RunnerErrorKind::Database(error), suite_directory);
    let connection = prepare_database(&fixture).map_err(database_error)?;
    run_setup_sql(&connection, &case.setup_sql).map_err(database_error)?;
    let created_tables = read_created_tables(&connection).map_err(database_error)?;
    let query = match &case.question {
        Question::WideTable { query, .. } => query_envelope("query", query.clone()),
        Question::Sql(text) => query_envelope("sql", Value::String(text.clone())),
    };
    let prepared = PreparedCase {
        model,
        model_text,
        load_options: load_options(),
        created_tables,
        query,
        result_binding: match &case.question {
            Question::WideTable { binding, .. } => *binding,
            Question::Sql(_) => ResultBinding::Sql,
        },
        security_context: security_context.clone(),
        expected: case.expected.clone(),
    };
    Ok((prepared, connection))
}

/// The text of the model `source`, and the path its errors name: the file of `modelFile`, read
/// relative to `suite_directory`, or the document of `modelInline`, loaded as a file would be
/// (CS-4.4), whose errors name the suite's folder.
fn model_text(
    source: &ModelSource,
    suite_directory: &Path,
) -> Result<(String, PathBuf), RunnerError> {
    match source {
        ModelSource::File(path) => {
            let path = suite_directory.join(path);
            read_text(&path).map(|text| (text, path))
        }
        ModelSource::Inline(document) => Ok((document.clone(), suite_directory.to_path_buf())),
    }
}

/// Executes the SQL commands that precede a case, in order, on `connection`, without the
/// compiler (CS-4.4). Their results are discarded: the script's expected output for them is
/// ignored.
fn run_setup_sql(connection: &Connection, commands: &[String]) -> Result<(), duckdb::Error> {
    commands
        .iter()
        .try_for_each(|command| connection.execute_batch(command))
}

/// The text of the script that `connect("<fixture>")` runs: `<fixture>/<fixture>.sql` of the
/// suite's folder (CS-4.4). A case without `connect` runs on an empty database.
fn data_script(fixture: Option<&str>, suite_directory: &Path) -> Result<String, RunnerError> {
    match fixture {
        Some(name) => read_text(&suite_directory.join(name).join(format!("{name}.sql"))),
        None => Ok(String::new()),
    }
}

/// The load options of CS-4.4.
fn load_options() -> LoadOptions {
    LoadOptions {
        grant_authenticated_to_all: true,
        ossie_format: OssieFormat::Development,
        namespace: DEFAULT_NAMESPACE.to_owned(),
        model_name: None,
        data_source: None,
    }
}

/// A query envelope with `time_zone: UTC` around the question, under `form` (`query` for the
/// wide-table form, `sql` for the SQL form). The question is kept unchanged, so a query the
/// compiler must reject reaches it as the suite wrote it.
fn query_envelope(form: &str, question: Value) -> Value {
    let mut envelope = json!({
        "contract": "menura.query",
        "contract_version": "1.0.0",
        "time_zone": "UTC",
    });
    if let Value::Object(members) = &mut envelope {
        members.insert(form.to_owned(), question);
    }
    envelope
}

/// The `source` of every dataset of the model, in document order.
fn dataset_sources(model: &Value) -> Vec<String> {
    model
        .get("datasets")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|dataset| dataset.get("source").and_then(Value::as_str))
        .map(str::to_owned)
        .collect()
}

fn parse_model(text: &str, path: &Path) -> Result<Value, RunnerError> {
    serde_saphyr::from_str(text)
        .map_err(|error| RunnerError::new(RunnerErrorKind::Malformed(error.to_string()), path))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cs_4_4_wraps_the_query_in_an_envelope_in_utc() {
        let question = json!({"dimensions": ["customers.region"], "unknown": null});
        assert_eq!(
            query_envelope("query", question.clone()),
            json!({
                "contract": "menura.query",
                "contract_version": "1.0.0",
                "time_zone": "UTC",
                "query": question,
            })
        );
    }

    #[test]
    fn cs_4_6_wraps_the_sql_text_in_the_sql_field() {
        let envelope = query_envelope("sql", Value::String("SELECT 1".to_owned()));
        assert_eq!(envelope["sql"], "SELECT 1");
        assert_eq!(envelope["time_zone"], "UTC");
    }

    #[test]
    fn cs_4_4_loads_in_the_development_format_granting_authenticated_to_all() {
        let options = load_options();
        assert_eq!(options.ossie_format, OssieFormat::Development);
        assert!(options.grant_authenticated_to_all);
    }

    #[test]
    fn cs_4_2_reads_the_sources_of_the_datasets() {
        let model = json!({"datasets": [{"source": "retail.orders"}, {"source": "a.b.c"}]});
        assert_eq!(dataset_sources(&model), ["retail.orders", "a.b.c"]);
    }

    #[test]
    fn cs_4_4_the_sql_commands_before_a_case_run_in_order_after_its_fixture() {
        let suite = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/ossie/query");
        let case = ScriptCase {
            id: None,
            line: 1,
            fixture: Some("scott".to_owned()),
            model: Ok(ModelSource::File("scott/scott_model.ossie.yaml".to_owned())),
            setup_sql: vec![
                "CREATE TABLE scott.setup_rows AS SELECT COUNT(*) AS n FROM scott.emp".to_owned(),
                "INSERT INTO scott.setup_rows SELECT n + 1 FROM scott.setup_rows".to_owned(),
                "SELECT * FROM scott.setup_rows".to_owned(),
            ],
            question: Question::Sql("SELECT 1".to_owned()),
            expected: ExpectedResult::Error("E_X".to_owned()),
        };
        let model = ModelSource::File("scott/scott_model.ossie.yaml".to_owned());
        let (prepared, connection) = prepare_case(&case, &model, &suite, &json!({})).unwrap();
        let counts: Vec<i64> = connection
            .prepare("SELECT n FROM scott.setup_rows ORDER BY n")
            .unwrap()
            .query_map([], |row| row.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(counts, [14, 15]);
        assert!(
            prepared
                .created_tables
                .iter()
                .any(|table| table.source == "scott.setup_rows")
        );
    }

    #[test]
    fn cs_4_4_model_inline_prepares_its_document_as_model_file_prepares_the_file() {
        let suite = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/ossie/query");
        let path = "scott/scott_model.ossie.yaml";
        let file = ModelSource::File(path.to_owned());
        let case = ScriptCase {
            id: None,
            line: 1,
            fixture: Some("scott".to_owned()),
            model: Ok(file.clone()),
            setup_sql: Vec::new(),
            question: Question::Sql("SELECT 1".to_owned()),
            expected: ExpectedResult::Rejection,
        };
        let inline = ModelSource::Inline(read_text(&suite.join(path)).unwrap());
        let (from_file, _) = prepare_case(&case, &file, &suite, &json!({})).unwrap();
        let (from_inline, _) = prepare_case(&case, &inline, &suite, &json!({})).unwrap();
        assert_eq!(from_inline, from_file);
        let malformed = ModelSource::Inline("name: [".to_owned());
        assert!(prepare_case(&case, &malformed, &suite, &json!({})).is_err());
    }

    #[test]
    fn cs_4_4_connect_runs_the_fixture_script_of_the_suite() {
        let suite = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../conformance/ossie/query");
        let script = data_script(Some("scott"), &suite).unwrap();
        assert!(script.contains("CREATE SCHEMA scott;"));
        assert_eq!(data_script(None, &suite).unwrap(), "");
    }
}

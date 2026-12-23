//! The replay of one captured call (CS-6.2, CS-6.3): the current compiler is given the captured
//! inputs and options, and its outcome and documents are compared with the captured ones.

use std::collections::BTreeMap;
use std::path::Path;

use menura_contracts::{ContractKind, ContractVersion};
use serde_json::Value;

use super::capture::{Capture, CapturedCall};
use super::changes::IntendedChanges;
use super::consumer::{ContractSchema, contract_of, schema_file_name, version_of};
use crate::error::RunnerError;
use crate::wrappers::{Expected, expected_result};

/// The schemas of every contract in one folder, by schema file name; a contract the folder
/// does not hold (one added after its release) is absent.
pub(crate) struct SchemaSet {
    schemas: BTreeMap<String, ContractSchema>,
}

impl SchemaSet {
    /// Reads the schema of every contract that `folder` holds.
    pub(crate) fn read(folder: &Path) -> Result<Self, RunnerError> {
        let mut schemas = BTreeMap::new();
        for kind in ContractKind::ALL {
            let name = schema_file_name(kind);
            if folder.join(&name).is_file() {
                schemas.insert(name, ContractSchema::read(folder, kind)?);
            }
        }
        Ok(Self { schemas })
    }

    fn of(&self, kind: ContractKind) -> Option<&ContractSchema> {
        self.schemas.get(&schema_file_name(kind))
    }
}

/// The outcome kind of an output (CS-6.2): a document of a contract, or the first error code.
#[derive(Debug, Clone, PartialEq, Eq)]
enum Outcome {
    Document(String),
    Error(String),
    Refused(String),
}

impl Outcome {
    fn of(document: &Value, is_error: bool) -> Self {
        let text = |value: Option<&Value>| value.and_then(Value::as_str).unwrap_or("").to_owned();
        if is_error {
            Self::Error(text(document.pointer("/errors/0/code")))
        } else {
            Self::Document(text(document.get("contract")))
        }
    }
}

/// What the replay of a capture compares against: the schemas of the release and current ones.
pub(crate) struct ReplayContext<'context> {
    pub capture: &'context Capture,
    pub captured_schemas: &'context SchemaSet,
    pub current_schemas: &'context SchemaSet,
    pub changes: &'context IntendedChanges,
}

/// The current output of a call: its outcome, its document and its audit record.
type CurrentOutput = (Outcome, Option<Value>, Option<Value>);

/// The problems of one captured call, empty when it replays as CS-6.2 and CS-6.3 require.
pub(crate) fn replay_call(
    context: &ReplayContext<'_>,
    call: &CapturedCall,
) -> Result<Vec<String>, RunnerError> {
    let capture = context.capture;
    let captured = capture.json(&call.output.document)?;
    let captured_audit = call
        .output
        .audit_record
        .as_deref()
        .map(|digest| capture.json(digest))
        .transpose()?;
    let mut problems: Vec<String> = [Some(&captured), captured_audit.as_ref()]
        .into_iter()
        .flatten()
        .filter_map(|document| old_output_problem(context, &call.case, document))
        .collect();
    let (outcome, current, current_audit) = current_output(capture, call)?;
    let captured_outcome = Outcome::of(&captured, call.output.is_error);
    if outcome != captured_outcome {
        if !is_explained(context, &call.case) {
            problems.push(format!(
                "outcome changed from {captured_outcome:?} to {outcome:?} (CS-6.2)"
            ));
        }
        return Ok(problems);
    }
    let pairs = [
        (current.as_ref(), Some(&captured)),
        (current_audit.as_ref(), captured_audit.as_ref()),
    ];
    for (now, then) in pairs {
        if let (Some(now), Some(then)) = (now, then) {
            problems.extend(new_output_problem(context.captured_schemas, now, then));
        }
    }
    Ok(problems)
}

/// What the current compiler gives for the captured inputs of `call`.
fn current_output(capture: &Capture, call: &CapturedCall) -> Result<CurrentOutput, RunnerError> {
    Ok(match expected_result(&capture.wrapper_call(call)?) {
        Ok(Expected::Output(output)) => {
            let document: Value = serde_json::from_str(&output.document).unwrap_or(Value::Null);
            let audit = output
                .audit_record
                .and_then(|text| serde_json::from_str(&text).ok());
            (
                Outcome::of(&document, output.is_error),
                Some(document),
                audit,
            )
        }
        Ok(Expected::Usage(error)) => (Outcome::Refused(error.to_string()), None, None),
        Err(error) => (Outcome::Refused(error.to_string()), None, None),
    })
}

/// Whether `changes.yaml` lists `case` with a release later than the capture (CS-6.4).
fn is_explained(context: &ReplayContext<'_>, case: &str) -> bool {
    ContractVersion::parse(&context.capture.version)
        .and_then(|version| context.changes.explaining(case, version))
        .is_some()
}

/// CS-6.3: a captured output validates against the consumer schema of the current version of
/// its contract, when both have the same major version. CS-6.4: a captured output that also
/// fails the schema of its own release broke its own contract, and a change listed for its case
/// excuses it; the capture stays unedited.
fn old_output_problem(context: &ReplayContext<'_>, case: &str, captured: &Value) -> Option<String> {
    let kind = contract_of(captured)?;
    let schema = context.current_schemas.of(kind)?;
    let version = version_of(captured)?;
    let reason = (version.major == schema.version.major)
        .then(|| schema.consumer_violation(captured))
        .flatten()?;
    let broke_its_own_contract = context
        .captured_schemas
        .of(kind)
        .and_then(|own| own.producer_violation(captured))
        .is_some();
    if broke_its_own_contract && is_explained(context, case) {
        return None;
    }
    Some(format!(
        "the captured {kind} fails the current consumer schema {}: {reason} (CS-6.3)",
        schema.version
    ))
}

/// CS-6.2: the current output validates against the consumer schema of the captured output's
/// contract version, when both have the same major version.
fn new_output_problem(
    captured_schemas: &SchemaSet,
    current: &Value,
    captured: &Value,
) -> Option<String> {
    let kind = contract_of(captured)?;
    let schema = captured_schemas.of(kind)?;
    let (then, now) = (version_of(captured)?, version_of(current)?);
    (then.major == now.major)
        .then(|| schema.consumer_violation(current))
        .flatten()
        .map(|reason| {
            format!(
                "the current {kind} fails the consumer schema {}: {reason} (CS-6.2)",
                schema.version
            )
        })
}

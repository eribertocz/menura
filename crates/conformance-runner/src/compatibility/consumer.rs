//! Consumer schemas (CON-6.4): a contract schema without its `"additionalProperties": false`,
//! so that a document with members of a later minor version still validates.

use std::fs;
use std::path::Path;

use menura_contracts::{ContractKind, ContractVersion, validate_against_schema};
use serde_json::Value;

use crate::error::{RunnerError, RunnerErrorKind};

/// The consumer schema of a contract schema: every `"additionalProperties": false` removed.
pub(crate) fn consumer_schema(schema: &Value) -> Value {
    match schema {
        Value::Object(members) => Value::Object(
            members
                .iter()
                .filter(|(name, value)| {
                    !(*name == "additionalProperties" && **value == Value::Bool(false))
                })
                .map(|(name, value)| (name.clone(), consumer_schema(value)))
                .collect(),
        ),
        Value::Array(values) => Value::Array(values.iter().map(consumer_schema).collect()),
        other => other.clone(),
    }
}

/// A contract schema read from a folder of schemas, with the version of its `$id`.
pub(crate) struct ContractSchema {
    /// The schema, as published.
    pub schema: Value,
    /// The version at the end of its `$id` (CON-0.3).
    pub version: ContractVersion,
}

impl ContractSchema {
    /// Reads the schema of `kind` from `folder`, which holds `<name>.schema.json` files.
    pub(crate) fn read(folder: &Path, kind: ContractKind) -> Result<Self, RunnerError> {
        let path = folder.join(schema_file_name(kind));
        let text = fs::read_to_string(&path)
            .map_err(|error| RunnerError::new(RunnerErrorKind::Unreadable(error), &path))?;
        let schema: Value = serde_json::from_str(&text).map_err(|error| {
            RunnerError::new(RunnerErrorKind::MalformedCapture(error.to_string()), &path)
        })?;
        let version = schema
            .get("$id")
            .and_then(Value::as_str)
            .and_then(|identifier| identifier.rsplit('/').next())
            .and_then(ContractVersion::parse)
            .ok_or_else(|| {
                RunnerError::new(
                    RunnerErrorKind::MalformedCapture("no version at the end of `$id`".to_owned()),
                    &path,
                )
            })?;
        Ok(Self { schema, version })
    }

    /// The first reason `document` does not validate against the schema as published, if any.
    pub(crate) fn producer_violation(&self, document: &Value) -> Option<String> {
        validate_against_schema(&self.schema, document)
            .err()
            .map(|violation| format!("{} at `{}`", violation.message, violation.pointer))
    }

    /// The first reason `document` does not validate against the consumer schema, if any.
    pub(crate) fn consumer_violation(&self, document: &Value) -> Option<String> {
        validate_against_schema(&consumer_schema(&self.schema), document)
            .err()
            .map(|violation| format!("{} at `{}`", violation.message, violation.pointer))
    }
}

/// The file of the schema of `kind`: `menura.compiled_plan` is `compiled-plan.schema.json`.
pub(crate) fn schema_file_name(kind: ContractKind) -> String {
    let name = kind.contract_name();
    let short = name.strip_prefix("menura.").unwrap_or(name);
    format!("{}.schema.json", short.replace('_', "-"))
}

/// The contract whose schema the `contract` member of an output document names: a contract by
/// its name or former name (CON-0.5), `menura.explanation` the compiled plan and
/// `menura.validation_report` the compile error (PLN-5.3, PLN-8).
pub(crate) fn contract_of(document: &Value) -> Option<ContractKind> {
    let name = document.get("contract")?.as_str()?;
    match name {
        "menura.explanation" | "semantic_compiler.explanation" => Some(ContractKind::CompiledPlan),
        "menura.validation_report" | "semantic_compiler.validation_report" => {
            Some(ContractKind::CompileError)
        }
        _ => ContractKind::ALL
            .into_iter()
            .find(|kind| name == kind.contract_name() || name == kind.former_contract_name()),
    }
}

/// The `contract_version` of an output document.
pub(crate) fn version_of(document: &Value) -> Option<ContractVersion> {
    document
        .get("contract_version")
        .and_then(Value::as_str)
        .and_then(ContractVersion::parse)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn con_6_4_the_consumer_schema_opens_every_closed_object() {
        let schema = json!({
            "type": "object",
            "additionalProperties": false,
            "properties": {"inner": {"type": "object", "additionalProperties": false},
                           "map": {"additionalProperties": {"type": "string"}}}
        });
        let expected = json!({
            "type": "object",
            "properties": {"inner": {"type": "object"},
                           "map": {"additionalProperties": {"type": "string"}}}
        });
        assert_eq!(consumer_schema(&schema), expected);
    }

    #[test]
    fn cs_6_2_output_documents_are_read_by_their_contract() {
        assert_eq!(
            schema_file_name(ContractKind::CompiledPlan),
            "compiled-plan.schema.json"
        );
        let explanation = json!({"contract": "menura.explanation"});
        assert_eq!(contract_of(&explanation), Some(ContractKind::CompiledPlan));
        let report = json!({"contract": "menura.validation_report"});
        assert_eq!(contract_of(&report), Some(ContractKind::CompileError));
        assert_eq!(contract_of(&json!({"contract": "other"})), None);
    }
}

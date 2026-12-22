//! Tests of the replay on a small capture written in a temporary folder.

use std::fs;
use std::path::{Path, PathBuf};

use menura_core::{Argument, CommandName};
use serde_json::{Value, json};

use super::replay_captures;
use crate::report::CaseStatus;
use crate::wrappers::{CallValue, Document, Expected, WrapperCall, expected_result, sha256};

/// The case whose `validate` call the capture holds: a load error with its first code.
const CASE: &str = "biz-1-2-display-name-001";
/// The captured release, with the current major version of every contract.
const VERSION: &str = "1.6.0";

fn repository() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Copies every schema of `spec/contracts/schemas/` into `target`.
fn copy_schemas(target: &Path) {
    fs::create_dir_all(target).unwrap();
    for entry in fs::read_dir(repository().join("spec/contracts/schemas")).unwrap() {
        let path = entry.unwrap().path();
        fs::copy(&path, target.join(path.file_name().unwrap())).unwrap();
    }
}

/// Writes `bytes` under its SHA-256 in `documents` and returns the digest.
fn store(documents: &Path, bytes: &[u8]) -> String {
    let digest = sha256(bytes);
    fs::write(documents.join(&digest), bytes).unwrap();
    digest
}

/// A capture of the `validate` call of [`CASE`] under `root/conformance/compat/<VERSION>/`,
/// its output passed through `alter`, beside a copy of the current schemas; returns the
/// conformance directory.
fn capture(name: &str, alter: impl Fn(Value) -> Value) -> PathBuf {
    let root = std::env::temp_dir().join(name);
    if root.exists() {
        fs::remove_dir_all(&root).unwrap();
    }
    let conformance = root.join("conformance");
    let folder = conformance.join("compat").join(VERSION);
    let documents = folder.join("documents");
    fs::create_dir_all(&documents).unwrap();
    copy_schemas(&root.join("spec/contracts/schemas"));
    copy_schemas(&folder.join("schemas"));
    fs::write(conformance.join("compat/changes.yaml"), "[]\n").unwrap();
    let inputs = repository().join("conformance/models").join(CASE);
    let model = fs::read(inputs.join("model.yaml")).unwrap();
    let catalog_schema = fs::read(inputs.join("catalog-schema.json")).unwrap();
    let call = WrapperCall {
        case: CASE.to_owned(),
        command: CommandName::Validate,
        arguments: vec![
            (Argument::Model, document(&model)),
            (Argument::CatalogSchema, document(&catalog_schema)),
        ],
    };
    let Ok(Expected::Output(output)) = expected_result(&call) else {
        panic!("the call of {CASE} gives no output");
    };
    let written = alter(serde_json::from_str(&output.document).unwrap());
    let calls = json!({
        "version": VERSION,
        "tag": format!("v{VERSION}"),
        "calls": [{
            "case": CASE,
            "command": "validate",
            "arguments": [
                ["model", {"document": store(&documents, &model)}],
                ["catalog_schema", {"document": store(&documents, &catalog_schema)}],
            ],
            "output": {
                "document": store(&documents, written.to_string().as_bytes()),
                "is_error": output.is_error,
                "audit_record": null,
            },
        }],
    });
    fs::write(folder.join("calls.json"), calls.to_string()).unwrap();
    conformance
}

fn document(bytes: &[u8]) -> CallValue {
    CallValue::Document(Document {
        path: None,
        bytes: bytes.to_vec(),
    })
}

#[test]
fn cs_6_2_an_unchanged_capture_replays() {
    let conformance = capture("menura-cs-6-2-unchanged", |output| output);
    let results = replay_captures(&conformance).unwrap();
    assert_eq!(results.len(), 1);
    assert_eq!(results[0].id.as_str(), format!("compat-{VERSION}-{CASE}"));
    assert_eq!(results[0].status, CaseStatus::Passed);
}

#[test]
fn cs_6_2_a_changed_first_code_fails_the_replay() {
    let conformance = capture("menura-cs-6-2-first-code", |mut output| {
        output["errors"][0]["code"] = json!("E0C-01");
        output
    });
    let results = replay_captures(&conformance).unwrap();
    let CaseStatus::Failed(reason) = &results[0].status else {
        panic!("a changed first code passed: {:?}", results[0].status);
    };
    assert!(reason.contains("outcome changed"), "{reason}");
    assert!(reason.contains("E0C-01"), "{reason}");
}

#[test]
fn cs_6_4_a_listed_change_explains_a_changed_first_code() {
    let conformance = capture("menura-cs-6-4-listed", |mut output| {
        output["errors"][0]["code"] = json!("E0C-01");
        output
    });
    fs::write(
        conformance.join("compat/changes.yaml"),
        format!("- {{case: {CASE}, release: 1.7.0, rule: BIZ-1.2}}\n"),
    )
    .unwrap();
    let results = replay_captures(&conformance).unwrap();
    assert_eq!(results[0].status, CaseStatus::Passed);
}

#[test]
fn cs_6_3_a_captured_output_failing_the_current_consumer_schema_fails() {
    let conformance = capture("menura-cs-6-3-old-output", |mut output| {
        output["errors"][0]["code"] = json!(7);
        output
    });
    let results = replay_captures(&conformance).unwrap();
    let CaseStatus::Failed(reason) = &results[0].status else {
        panic!("an invalid captured output passed");
    };
    assert!(reason.contains("(CS-6.3)"), "{reason}");
}

#[test]
fn cs_6_1_a_document_whose_digest_is_not_its_name_is_malformed() {
    let conformance = capture("menura-cs-6-1-digest", |output| output);
    let documents = conformance.join("compat").join(VERSION).join("documents");
    for entry in fs::read_dir(&documents).unwrap() {
        fs::write(entry.unwrap().path(), b"altered").unwrap();
    }
    assert!(replay_captures(&conformance).is_err());
}

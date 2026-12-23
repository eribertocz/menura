//! The compatibility suite (CS-6, CON-6.5): the inputs and outputs captured at each release tag
//! under `conformance/compat/<version>/` are replayed against the current compiler.
//!
//! Each captured call is compiled again with its captured inputs and options. Its outcome kind
//! (a document of the same contract, or the same first error code) must be the captured one,
//! unless `conformance/compat/changes.yaml` lists the case with a later release (CS-6.4); the
//! current output must validate against the consumer schema of the captured output's contract
//! version (CS-6.2); and the captured output must validate against the consumer schema of the
//! current version of its contract (CS-6.3), each when both have the same major version. A
//! captured output that fails CS-6.3 because its release broke a rule of its own contract (it
//! also fails the schema of that release) is excused when `changes.yaml` lists its case with a
//! later release (CS-6.4); the capture itself is never edited.

mod capture;
mod changes;
mod consumer;
mod replay;
#[cfg(test)]
mod tests;

use std::fs;
use std::path::Path;

use capture::Capture;
use changes::IntendedChanges;
use replay::{ReplayContext, SchemaSet, replay_call};

use crate::case::{CaseId, RuleId};
use crate::error::{RunnerError, RunnerErrorKind};
use crate::report::{CaseResult, CaseStatus};

/// The folder of the captures, under the conformance directory (CS-1).
const COMPAT: &str = "compat";
/// The file of intended changes (CS-6.4).
const CHANGES: &str = "changes.yaml";
/// The rules every replayed case covers.
const RULES: [&str; 3] = ["CON-6.5", "CS-6.2", "CS-6.3"];

/// Replays every capture of `conformance_directory/compat/` and returns one result per captured
/// case, named `compat-<version>-<case>`; none when the folder does not exist. The current
/// schemas are read from `spec/contracts/schemas/` beside the conformance directory.
///
/// # Errors
///
/// Returns a [`RunnerError`] when a capture or `changes.yaml` cannot be read or is malformed.
pub fn replay_captures(conformance_directory: &Path) -> Result<Vec<CaseResult>, RunnerError> {
    let compat = conformance_directory.join(COMPAT);
    if !compat.is_dir() {
        return Ok(Vec::new());
    }
    let changes = IntendedChanges::read(&compat.join(CHANGES))?;
    let current_schemas =
        SchemaSet::read(&conformance_directory.join("../spec/contracts/schemas"))?;
    let mut results = Vec::new();
    for folder in capture_folders(&compat)? {
        let capture = Capture::read(&folder)?;
        let captured_schemas = SchemaSet::read(&capture.schemas())?;
        let context = ReplayContext {
            capture: &capture,
            captured_schemas: &captured_schemas,
            current_schemas: &current_schemas,
            changes: &changes,
        };
        results.extend(replay_capture(&context)?);
    }
    Ok(results)
}

/// The capture folders of `compat`, in name order.
fn capture_folders(compat: &Path) -> Result<Vec<std::path::PathBuf>, RunnerError> {
    let entries = fs::read_dir(compat)
        .map_err(|error| RunnerError::new(RunnerErrorKind::Unreadable(error), compat))?;
    let mut folders = Vec::new();
    for entry in entries {
        let entry =
            entry.map_err(|error| RunnerError::new(RunnerErrorKind::Unreadable(error), compat))?;
        if entry.path().is_dir() {
            folders.push(entry.path());
        }
    }
    folders.sort();
    Ok(folders)
}

/// One result per case of a capture, its problems joined.
fn replay_capture(context: &ReplayContext<'_>) -> Result<Vec<CaseResult>, RunnerError> {
    let mut cases: Vec<(String, Vec<String>)> = Vec::new();
    for call in &context.capture.calls {
        let problems = replay_call(context, call)?;
        let problems = problems
            .into_iter()
            .map(|problem| format!("{}: {problem}", call_label(call)));
        match cases.iter_mut().find(|(case, _)| *case == call.case) {
            Some((_, found)) => found.extend(problems),
            None => cases.push((call.case.clone(), problems.collect())),
        }
    }
    Ok(cases
        .into_iter()
        .map(|(case, problems)| CaseResult {
            id: CaseId::new(format!("compat-{}-{case}", context.capture.version)),
            rules: RULES.iter().map(|rule| RuleId::new(rule)).collect(),
            status: if problems.is_empty() {
                CaseStatus::Passed
            } else {
                CaseStatus::Failed(problems.join("; "))
            },
        })
        .collect())
}

fn call_label(call: &capture::CapturedCall) -> String {
    format!("`{}` of {}", call.command(), call.case)
}

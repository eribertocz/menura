//! A captured release (CS-6.1): its calls, its documents by SHA-256 and its contract schemas,
//! as `scripts/ci/capture_compatibility.py` writes them under `conformance/compat/<version>/`.

use std::fs;
use std::path::{Path, PathBuf};

use menura_core::{Argument, CommandName};
use serde::Deserialize;
use serde_json::Value;

use crate::error::{RunnerError, RunnerErrorKind};
use crate::wrappers::{CallValue, Document, WrapperCall, sha256};

/// One argument of a captured call: a document by its SHA-256, or an options value.
#[derive(Debug, Clone, Deserialize)]
#[serde(rename_all = "snake_case", deny_unknown_fields)]
enum CapturedArgument {
    Document(String),
    Options(Value),
}

/// What the release returned for a call: documents by their SHA-256.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CapturedOutput {
    pub document: String,
    pub is_error: bool,
    pub audit_record: Option<String>,
}

/// One captured call.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(crate) struct CapturedCall {
    pub case: String,
    command: String,
    arguments: Vec<(String, CapturedArgument)>,
    pub output: CapturedOutput,
}

/// The file `calls.json` of a capture.
#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct CallsFile {
    version: String,
    #[serde(rename = "tag")]
    _tag: String,
    calls: Vec<CapturedCall>,
}

/// A captured release.
#[derive(Debug)]
pub(crate) struct Capture {
    /// The version of the release, the name of its folder.
    pub version: String,
    /// The calls, in the order they were captured.
    pub calls: Vec<CapturedCall>,
    folder: PathBuf,
}

impl CapturedCall {
    /// The command name, as captured.
    pub(crate) fn command(&self) -> &str {
        &self.command
    }
}

impl Capture {
    /// Reads the capture in `folder`, whose name is its version.
    pub(crate) fn read(folder: &Path) -> Result<Self, RunnerError> {
        let path = folder.join("calls.json");
        let text = fs::read_to_string(&path)
            .map_err(|error| RunnerError::new(RunnerErrorKind::Unreadable(error), &path))?;
        let file: CallsFile =
            serde_json::from_str(&text).map_err(|error| malformed(&path, error.to_string()))?;
        let named = folder.file_name().and_then(|name| name.to_str());
        if named != Some(file.version.as_str()) {
            return Err(malformed(
                &path,
                format!("version `{}` is not its folder", file.version),
            ));
        }
        Ok(Self {
            version: file.version,
            calls: file.calls,
            folder: folder.to_path_buf(),
        })
    }

    /// The bytes of the document whose SHA-256 is `digest`, checked against it.
    pub(crate) fn document(&self, digest: &str) -> Result<Vec<u8>, RunnerError> {
        let path = self.folder.join("documents").join(digest);
        let bytes = fs::read(&path)
            .map_err(|error| RunnerError::new(RunnerErrorKind::Unreadable(error), &path))?;
        if sha256(&bytes) != digest {
            return Err(malformed(&path, "its SHA-256 is not its name".to_owned()));
        }
        Ok(bytes)
    }

    /// The JSON document whose SHA-256 is `digest`.
    pub(crate) fn json(&self, digest: &str) -> Result<Value, RunnerError> {
        let bytes = self.document(digest)?;
        serde_json::from_slice(&bytes).map_err(|error| malformed(&self.folder, error.to_string()))
    }

    /// The folder of the contract schemas of the release.
    pub(crate) fn schemas(&self) -> PathBuf {
        self.folder.join("schemas")
    }

    /// The call as the current wrappers receive it, with the captured documents and options.
    pub(crate) fn wrapper_call(&self, call: &CapturedCall) -> Result<WrapperCall, RunnerError> {
        let calls_file = self.folder.join("calls.json");
        let command = CommandName::from_name(&call.command)
            .map_err(|_| malformed(&calls_file, format!("unknown command `{}`", call.command)))?;
        let mut arguments = Vec::with_capacity(call.arguments.len());
        for (name, value) in &call.arguments {
            let argument = Argument::from_name(name)
                .ok_or_else(|| malformed(&calls_file, format!("unknown argument `{name}`")))?;
            let value = match value {
                CapturedArgument::Document(digest) => CallValue::Document(Document {
                    path: None,
                    bytes: self.document(digest)?,
                }),
                CapturedArgument::Options(options) => CallValue::Options(options.clone()),
            };
            arguments.push((argument, value));
        }
        Ok(WrapperCall {
            case: call.case.clone(),
            command,
            arguments,
        })
    }
}

fn malformed(path: &Path, message: String) -> RunnerError {
    RunnerError::new(RunnerErrorKind::MalformedCapture(message), path)
}

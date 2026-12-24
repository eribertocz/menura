//! `compile` and `explain` (ARC-5.7).

use std::fs;
use std::path::Path;
use std::process::ExitCode;

use super::{Loaded, load_handle, read, write_document, write_error};
use crate::arguments::UsageError;
use crate::files::CompileFiles;
use menura_core::{
    AuditRecordDocument, CompileRequest, CompileResult, audit_record_json, check_audit_record,
    compile_request, explain_request, parse_compile_request, plan_json,
};

/// Runs `compile`: writes the audit record to `--audit-record` with `audit: true`, then the
/// compiled plan (exit `0`) or the compile error (exit `1`). `audit: true` without
/// `--audit-record`, or the flag without `audit: true`, is a usage error; a record that cannot
/// be written exits `2` with nothing on standard output (ARC-5.7).
pub(super) fn run_compile(files: &CompileFiles) -> Result<ExitCode, UsageError> {
    let request = compile_request_of(files.compile_options.as_deref())?;
    check_audit_record(&request.options, files.audit_record.is_some())?;
    let (query, security_context) = (read(&files.query)?, read(&files.security_context)?);
    let handle = match load_handle(&files.handle)? {
        Loaded::Handle(handle) => handle,
        Loaded::Error(error) => return write_error(&error),
    };
    let compilation = compile_request(&handle, &query, &security_context, &request);
    if let (Some(path), Some(record)) = (&files.audit_record, &compilation.audit) {
        write_record(path, record)?;
    }
    write_result(compilation.result)
}

/// Runs `explain`: writes the explanation (exit `0`) or the compile error (exit `1`); `audit`
/// and `actor` are ignored (ARC-5.7, PLN-8.3).
pub(super) fn run_explain(files: &CompileFiles) -> Result<ExitCode, UsageError> {
    let request = compile_request_of(files.compile_options.as_deref())?;
    let (query, security_context) = (read(&files.query)?, read(&files.security_context)?);
    let handle = match load_handle(&files.handle)? {
        Loaded::Handle(handle) => handle,
        Loaded::Error(error) => return write_error(&error),
    };
    write_result(explain_request(
        &handle,
        &query,
        &security_context,
        &request,
    ))
}

/// The compile request of the compile options file at `path`, its options and result binding,
/// or the defaults when no file is given (ARC-5.7, QRY-8).
fn compile_request_of(path: Option<&Path>) -> Result<CompileRequest, UsageError> {
    match path {
        Some(path) => Ok(parse_compile_request(&read(path)?)?),
        None => Ok(CompileRequest::default()),
    }
}

/// Writes the audit record `record` to the file at `path` (ARC-5.7).
fn write_record(path: &Path, record: &AuditRecordDocument) -> Result<(), UsageError> {
    let text = audit_record_json(record).map_err(|error| UsageError(error.to_string()))?;
    fs::write(path, format!("{text}\n")).map_err(|error| {
        UsageError(format!(
            "cannot write the audit record `{}`: {error}",
            path.display()
        ))
    })
}

/// Writes the plan or explanation (exit `0`) or the compile error (exit `1`).
fn write_result(result: CompileResult) -> Result<ExitCode, UsageError> {
    match result {
        CompileResult::Plan(plan) => write_document(plan_json(&plan), ExitCode::SUCCESS),
        CompileResult::Error(error) => write_error(&error),
        _ => Err(UsageError(
            "`core` returned a compile result this command does not know".to_owned(),
        )),
    }
}

//! Runs a tool call: the same `core` functions, in the same order, as the CLI command, with the
//! documents of the members instead of files (ARC-6.1, ARC-6.8).

use menura_core::{
    Argument, CompileErrorDocument, CompileRequest, CompileResult, Dialect, Handle, LoadOptions,
    OutputError, UsageError, UsageReason, audit_record_json, compile_request, dependencies,
    dependencies_json, describe, diff, diff_json, document_json, explain_request, integrity_checks,
    integrity_checks_json, load, migrate, migration_report_json, parse_compile_request,
    parse_dialect, parse_load_options, validate,
};

use crate::arguments::ToolCall;

/// The result of a tool: its text content items and whether the CLI would exit `1`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct ToolOutput {
    /// The output document, then the audit record when there is one (ARC-6.8).
    pub(crate) texts: Vec<String>,
    /// True exactly when the CLI would exit `1` (ARC-5.4).
    pub(crate) is_error: bool,
}

/// Why a tool call gave no result: the usage error of its arguments, or an output document
/// that could not be written (the CLI exits `2` for both).
#[derive(Debug)]
pub(crate) enum CallFailure {
    /// The arguments are refused (ARC-6.7).
    Usage(UsageError),
    /// The output document could not be written as JSON.
    Output(OutputError),
}

impl From<UsageError> for CallFailure {
    fn from(error: UsageError) -> Self {
        Self::Usage(error)
    }
}

impl From<OutputError> for CallFailure {
    fn from(error: OutputError) -> Self {
        Self::Output(error)
    }
}

/// Runs `call` and returns its result.
///
/// # Errors
///
/// [`CallFailure`] when an option or the dialect is refused, or a document cannot be written.
pub(crate) fn run_call(call: &ToolCall) -> Result<ToolOutput, CallFailure> {
    run_named(call.command.name(), call)
}

/// Runs `call` as the tool whose name is `name` (`CommandName::name`). A name this server has
/// no tool for is refused as an unknown tool, so that a command added to `core` is never run as
/// another one (CON-6.6a).
fn run_named(name: &str, call: &ToolCall) -> Result<ToolOutput, CallFailure> {
    match name {
        "validate" => run_validate(call),
        "compile" => run_compile(call),
        "explain" => run_explain(call),
        "describe" => run_describe(call),
        "integrity_checks" => run_integrity_checks(call),
        "dependencies" => run_dependencies(call),
        "migrate" => run_migrate(call),
        "diff" => run_diff(call),
        _ => Err(CallFailure::Usage(UsageError::new(
            None,
            UsageReason::UnknownCommand(name.to_owned()),
        ))),
    }
}

/// A successful document.
fn success(text: String) -> ToolOutput {
    ToolOutput {
        texts: vec![text],
        is_error: false,
    }
}

/// A compile error: the CLI exits `1`.
fn failure(error: &CompileErrorDocument) -> Result<ToolOutput, CallFailure> {
    Ok(ToolOutput {
        texts: vec![document_json(error)?],
        is_error: true,
    })
}

/// The load options of the call, or the defaults (ARC-5.5).
fn load_options(call: &ToolCall) -> Result<LoadOptions, UsageError> {
    call.options(Argument::LoadOptions)
        .map_or_else(|| Ok(LoadOptions::default()), parse_load_options)
}

/// The compile request of the call's compile options, its options and result binding, or the
/// defaults (ARC-5.7, QRY-8).
fn compile_request_of(call: &ToolCall) -> Result<CompileRequest, UsageError> {
    call.options(Argument::CompileOptions)
        .map_or_else(|| Ok(CompileRequest::default()), parse_compile_request)
}

/// Loads the model of `model` against the catalog schema of `catalog_schema`, with the catalog
/// state when the tool takes one and the call gives it.
fn load_model(
    call: &ToolCall,
    model: Argument,
    catalog_schema: Argument,
    options: &LoadOptions,
) -> Result<Result<Handle, CompileErrorDocument>, UsageError> {
    let state = if call
        .command
        .optional_arguments()
        .contains(&Argument::CatalogState)
    {
        call.bytes(Argument::CatalogState)
    } else {
        None
    };
    Ok(load(
        call.required(model)?,
        call.required(catalog_schema)?,
        state,
        options,
    ))
}

/// Loads the handle of `compile`, `explain` and `describe` (ARC-5.7, ARC-5.8).
fn load_handle(call: &ToolCall) -> Result<Result<Handle, CompileErrorDocument>, UsageError> {
    let options = load_options(call)?;
    load_model(call, Argument::Model, Argument::CatalogSchema, &options)
}

fn run_validate(call: &ToolCall) -> Result<ToolOutput, CallFailure> {
    let options = load_options(call)?;
    let report = validate(
        call.required(Argument::Model)?,
        call.required(Argument::CatalogSchema)?,
        &options,
    );
    Ok(ToolOutput {
        texts: vec![document_json(&report)?],
        is_error: !report.errors.is_empty(),
    })
}

/// `compile`: the plan or the compile error, then the audit record when `audit` is true and
/// `compile` ran (ARC-6.8).
fn run_compile(call: &ToolCall) -> Result<ToolOutput, CallFailure> {
    let request = compile_request_of(call)?;
    let handle = match load_handle(call)? {
        Ok(handle) => handle,
        Err(error) => return failure(&error),
    };
    let compilation = compile_request(
        &handle,
        call.required(Argument::Query)?,
        call.required(Argument::SecurityContext)?,
        &request,
    );
    let mut output = compile_output(&compilation.result)?;
    if let Some(record) = &compilation.audit {
        output.texts.push(audit_record_json(record)?);
    }
    Ok(output)
}

fn run_explain(call: &ToolCall) -> Result<ToolOutput, CallFailure> {
    let request = compile_request_of(call)?;
    let handle = match load_handle(call)? {
        Ok(handle) => handle,
        Err(error) => return failure(&error),
    };
    compile_output(&explain_request(
        &handle,
        call.required(Argument::Query)?,
        call.required(Argument::SecurityContext)?,
        &request,
    ))
}

fn compile_output(result: &CompileResult) -> Result<ToolOutput, CallFailure> {
    Ok(ToolOutput {
        texts: vec![result.json()?],
        is_error: result.is_error(),
    })
}

fn run_describe(call: &ToolCall) -> Result<ToolOutput, CallFailure> {
    let handle = match load_handle(call)? {
        Ok(handle) => handle,
        Err(error) => return failure(&error),
    };
    let result = describe(&handle, call.required(Argument::SecurityContext)?);
    Ok(ToolOutput {
        texts: vec![result.json()?],
        is_error: result.is_error(),
    })
}

fn run_integrity_checks(call: &ToolCall) -> Result<ToolOutput, CallFailure> {
    let dialect = call
        .text(Argument::Dialect)
        .map_or(Ok(Dialect::Duckdb), parse_dialect)?;
    let options = load_options(call)?;
    let handle = match load_model(call, Argument::Model, Argument::CatalogSchema, &options)? {
        Ok(handle) => handle,
        Err(error) => return failure(&error),
    };
    match integrity_checks(&handle, dialect) {
        Ok(document) => Ok(success(integrity_checks_json(&document)?)),
        Err(error) => failure(&error),
    }
}

fn run_dependencies(call: &ToolCall) -> Result<ToolOutput, CallFailure> {
    let options = load_options(call)?;
    let handle = match load_model(call, Argument::Model, Argument::CatalogSchema, &options)? {
        Ok(handle) => handle,
        Err(error) => return failure(&error),
    };
    match dependencies(&handle) {
        Ok(document) => Ok(success(dependencies_json(&document)?)),
        Err(error) => failure(&error),
    }
}

fn run_migrate(call: &ToolCall) -> Result<ToolOutput, CallFailure> {
    let options = load_options(call)?;
    match migrate(call.required(Argument::Model)?, &options) {
        Ok(report) => Ok(success(migration_report_json(&report)?)),
        Err(error) => failure(&error),
    }
}

/// `diff`: both models with the same load options, old first (ARC-5.6, DEP-4.4).
fn run_diff(call: &ToolCall) -> Result<ToolOutput, CallFailure> {
    let options = load_options(call)?;
    let old = match load_model(
        call,
        Argument::OldModel,
        Argument::OldCatalogSchema,
        &options,
    )? {
        Ok(handle) => handle,
        Err(error) => return failure(&error),
    };
    let new = match load_model(
        call,
        Argument::NewModel,
        Argument::NewCatalogSchema,
        &options,
    )? {
        Ok(handle) => handle,
        Err(error) => return failure(&error),
    };
    match dependencies(&old).and_then(|old| dependencies(&new).and_then(|new| diff(&old, &new))) {
        Ok(document) => Ok(success(diff_json(&document)?)),
        Err(error) => failure(&error),
    }
}

#[cfg(test)]
mod tests {
    use menura_core::CommandName;
    use serde_json::json;

    use super::*;
    use crate::arguments::parse_call;

    /// The reason `name` refuses the call of `migrate` without a model text: a tool with that name
    /// reads the model and refuses it, an unknown tool refuses the name.
    fn refusal(name: &str) -> Option<UsageReason> {
        let call = parse_call("migrate", Some(&json!({"model": ""}))).unwrap();
        match run_named(name, &call) {
            Err(CallFailure::Usage(error)) => Some(error.reason),
            _ => None,
        }
    }

    #[test]
    fn con_6_6a_every_command_of_core_has_a_tool() {
        for command in CommandName::ALL {
            assert_ne!(
                refusal(command.name()),
                Some(UsageReason::UnknownCommand(command.name().to_owned())),
                "{command:?}"
            );
        }
    }

    #[test]
    fn con_6_6a_a_tool_this_server_does_not_know_is_refused() {
        assert_eq!(
            refusal("run"),
            Some(UsageReason::UnknownCommand("run".to_owned()))
        );
    }
}

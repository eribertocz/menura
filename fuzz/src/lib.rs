//! The functions of the fuzz targets of T11, one per input contract, each calling only the
//! public functions of `menura-core`.
//!
//! A fuzz input is the target's documents in the order of [`Target::documents`], separated by
//! one NUL byte. An input fails when the process aborts (a panic, a stack overflow, too much
//! memory or time, THR-4.1, THR-4.2) or when a document the target returns carries
//! `E_INTERNAL` (PLN-5.1a, T12): [`run`] reports the latter as a [`Failure`].
//!
//! # Example
//!
//! ```
//! use menura_fuzz::{Target, run};
//!
//! assert!(run(Target::Model, b"version: \"0.1.1\"\0{}").is_ok());
//! ```

#![forbid(unsafe_code)]

use std::fmt;

use menura_core::{
    CompileErrorDocument, CompileOptions, CompileResult, DescribeResult, Diagnostic, Handle,
    LoadOptions, compile, describe, load, validate, with_state,
};

/// The code of a compiler defect (PLN-5.1a).
const INTERNAL: &str = "E_INTERNAL";

/// A fuzz target (T11).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    /// Model and catalog schema: `load` and `validate`.
    Model,
    /// Model, catalog schema and catalog state: `load` and `with_state`.
    Catalog,
    /// Model, catalog schema and security context: `describe`.
    SecurityContext,
    /// Model, catalog schema, security context and a query envelope of the QRY-3 form:
    /// `compile`.
    QueryJson,
    /// Model, catalog schema, security context and a query envelope of the QRY-5 form:
    /// `compile`.
    QuerySql,
}

/// A fuzz input that fails without aborting: a returned document carries `E_INTERNAL`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    /// The function whose document carries `E_INTERNAL`.
    pub function: &'static str,
}

impl fmt::Display for Failure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(formatter, "E_INTERNAL from `{}`", self.function)
    }
}

impl Target {
    /// Every target, in the order of T11.
    pub const ALL: [Self; 5] = [
        Self::Model,
        Self::Catalog,
        Self::SecurityContext,
        Self::QueryJson,
        Self::QuerySql,
    ];

    /// The target's name, as `cargo fuzz` and `just fuzz` know it.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Model => "model",
            Self::Catalog => "catalog",
            Self::SecurityContext => "security-context",
            Self::QueryJson => "query-json",
            Self::QuerySql => "query-sql",
        }
    }

    /// The target named `name`.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|target| target.name() == name)
    }

    /// The documents of an input of the target, in order.
    #[must_use]
    pub fn documents(self) -> &'static [&'static str] {
        match self {
            Self::Model => &["model", "catalog schema"],
            Self::Catalog => &["model", "catalog schema", "catalog state"],
            Self::SecurityContext => &["model", "catalog schema", "security context"],
            Self::QueryJson | Self::QuerySql => {
                &["model", "catalog schema", "security context", "query"]
            }
        }
    }
}

/// Runs the function of `target` on the fuzz input `data`. A part missing from `data` is
/// passed as an empty document, and the last part keeps any further NUL bytes.
///
/// # Errors
///
/// A [`Failure`] when a document the target returns carries `E_INTERNAL`.
pub fn run(target: Target, data: &[u8]) -> Result<(), Failure> {
    let count = target.documents().len();
    let mut parts: Vec<&[u8]> = data.splitn(count, |byte| *byte == 0).collect();
    parts.resize(count, &[]);
    let (model, schema) = (parts[0], parts[1]);
    let options = LoadOptions::default();
    let loaded = load(model, schema, None, &options);
    match target {
        Target::Model => {
            check("validate", &validate(model, schema, &options))?;
            loaded_check(&loaded).map(|_| ())
        }
        Target::Catalog => {
            let Some(handle) = loaded_check(&loaded)? else {
                return Ok(());
            };
            diagnostics("with_state", with_state(handle, parts[2]).warnings())
        }
        Target::SecurityContext => {
            let Some(handle) = loaded_check(&loaded)? else {
                return Ok(());
            };
            match describe(handle, parts[2]) {
                DescribeResult::Description(_) => Ok(()),
                DescribeResult::Error(error) => check("describe", &error),
            }
        }
        Target::QueryJson | Target::QuerySql => {
            let Some(handle) = loaded_check(&loaded)? else {
                return Ok(());
            };
            let compilation = compile(handle, parts[3], parts[2], &CompileOptions::default());
            match compilation.result {
                CompileResult::Plan(plan) => {
                    diagnostics("compile", handle.warnings().chain(plan_warnings(&plan)))
                }
                CompileResult::Error(error) => check("compile", &error),
            }
        }
    }
}

/// The handle `load` returned, after checking its warnings, or `None` after checking its error.
fn loaded_check(loaded: &Result<Handle, CompileErrorDocument>) -> Result<Option<&Handle>, Failure> {
    match loaded {
        Ok(handle) => diagnostics("load", handle.warnings()).map(|()| Some(handle)),
        Err(error) => check("load", error).map(|()| None),
    }
}

fn plan_warnings(plan: &menura_core::CompiledPlanDocument) -> impl Iterator<Item = &Diagnostic> {
    plan.warnings.iter()
}

/// Fails when an error or a warning of `document` carries `E_INTERNAL`.
fn check(function: &'static str, document: &CompileErrorDocument) -> Result<(), Failure> {
    diagnostics(function, document.errors.iter().chain(&document.warnings))
}

fn diagnostics<'document>(
    function: &'static str,
    mut found: impl Iterator<Item = &'document Diagnostic>,
) -> Result<(), Failure> {
    if found.any(|diagnostic| diagnostic.code == INTERNAL) {
        Err(Failure { function })
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn t11_every_target_has_its_name_and_documents() {
        for target in Target::ALL {
            assert_eq!(Target::parse(target.name()), Some(target));
            assert!(target.documents().len() >= 2);
        }
        assert_eq!(Target::parse("other"), None);
    }

    #[test]
    fn t11_missing_documents_are_empty_and_never_fail() {
        for target in Target::ALL {
            assert_eq!(run(target, b""), Ok(()));
            assert_eq!(run(target, b"\0\0\0\0\0\0"), Ok(()));
        }
    }

    #[test]
    fn t12_an_internal_code_fails_and_any_other_passes() {
        let internal = Diagnostic {
            code: INTERNAL.to_owned(),
            message: String::new(),
            location: None,
            alternatives: None,
        };
        let other = Diagnostic {
            code: "E0A-01".to_owned(),
            ..internal.clone()
        };
        assert_eq!(
            diagnostics("load", [&other, &internal].into_iter()),
            Err(Failure { function: "load" })
        );
        assert_eq!(diagnostics("load", [&other].into_iter()), Ok(()));
    }
}

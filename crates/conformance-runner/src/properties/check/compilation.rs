//! Loading and compiling the documents of an input set through `core`.

use menura_core::{
    CompileErrorDocument, CompileOptions, CompileResult, CompiledPlanDocument, Dialect,
    LoadOptions, compile, load,
};

use crate::properties::render::Documents;

/// The outcome of compiling an input set: its plan, or its first error.
#[derive(Debug, Clone, PartialEq)]
pub enum Compiled {
    /// The compiled plan.
    Plan(Box<CompiledPlanDocument>),
    /// The first error of the load or of the compilation.
    Error {
        /// Its code.
        code: String,
        /// Its message.
        message: String,
    },
}

/// Loads the model and catalog schema of `documents` with the default load options, then
/// compiles their query for their security context with the default compile options.
#[must_use]
pub fn compile_documents(documents: &Documents) -> Compiled {
    compile_documents_for(documents, Dialect::Duckdb)
}

/// As [`compile_documents`], for `dialect`.
#[must_use]
pub fn compile_documents_for(documents: &Documents, dialect: Dialect) -> Compiled {
    let handle = match load(
        documents.model.as_bytes(),
        documents.catalog_schema.as_bytes(),
        None,
        &LoadOptions::default(),
    ) {
        Ok(handle) => handle,
        Err(error) => return first_error(&error),
    };
    let mut options = CompileOptions::default();
    options.dialect = dialect;
    let compilation = compile(
        &handle,
        documents.query.as_bytes(),
        documents.security_context.as_bytes(),
        &options,
    );
    match compilation.result {
        CompileResult::Plan(plan) => Compiled::Plan(plan),
        CompileResult::Error(error) => first_error(&error),
        _ => Compiled::Error {
            code: "E_INTERNAL".to_owned(),
            message: "a compile result this runner does not know".to_owned(),
        },
    }
}

fn first_error(document: &CompileErrorDocument) -> Compiled {
    let (code, message) = document.errors.first().map_or_else(
        || {
            (
                "E_INTERNAL".to_owned(),
                "an error document without errors".to_owned(),
            )
        },
        |error| (error.code.clone(), error.message.clone()),
    );
    Compiled::Error { code, message }
}

impl Compiled {
    /// The first error code, or `None` for a plan.
    #[must_use]
    pub fn code(&self) -> Option<&str> {
        match self {
            Self::Plan(_) => None,
            Self::Error { code, .. } => Some(code),
        }
    }
}

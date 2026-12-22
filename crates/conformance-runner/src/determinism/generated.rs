//! The calls of T8: `compile` over every input set of the failure corpus (T10) and over the
//! input sets generated from seed `1` (T9), as the determinism check runs them over the
//! conformance cases.

use std::path::Path;

use menura_core::{Argument, CommandName};
use serde_json::json;

use crate::error::RunnerError;
use crate::properties::corpus::entries;
use crate::properties::property::Property;
use crate::properties::{InputSet, generate, render};
use crate::wrappers::{CallValue, Document, WrapperCall};

/// Which generated input sets a run compiles (T9).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Generation {
    /// The seed.
    pub seed: u64,
    /// How many input sets, from index `0`.
    pub count: u64,
}

impl Default for Generation {
    /// The input sets of a pull request: 256 from seed `1` (T9).
    fn default() -> Self {
        Self {
            seed: 1,
            count: 256,
        }
    }
}

/// The `compile` calls of every corpus entry (T10), then of the input sets of `generation`.
///
/// # Errors
///
/// Returns a [`RunnerError`] when an entry of the corpus cannot be read.
pub fn generated_calls(
    conformance_directory: &Path,
    generation: Generation,
) -> Result<Vec<WrapperCall>, RunnerError> {
    let mut calls = Vec::new();
    for property in Property::ALL {
        for entry in entries(conformance_directory, property.folder())? {
            calls.push(compile_call(
                format!("properties/{}", entry.name),
                &entry.input,
            ));
        }
    }
    let Generation { seed, count } = generation;
    for index in 0..count {
        let input = generate(seed, index);
        calls.push(compile_call(
            format!("generated seed {seed} input set {index}"),
            &input,
        ));
    }
    Ok(calls)
}

fn compile_call(case: String, input: &InputSet) -> WrapperCall {
    let documents = render(input);
    let document = |text: &str| {
        CallValue::Document(Document {
            path: None,
            bytes: text.as_bytes().to_vec(),
        })
    };
    WrapperCall {
        case,
        command: CommandName::Compile,
        arguments: vec![
            (Argument::Model, document(&documents.model)),
            (Argument::CatalogSchema, document(&documents.catalog_schema)),
            (Argument::Query, document(&documents.query)),
            (
                Argument::SecurityContext,
                document(&documents.security_context),
            ),
            (Argument::CompileOptions, CallValue::Options(json!({}))),
        ],
    }
}

//! Helpers for the tests that read the internal model, which `core` keeps private (CON-6.6).
//!
//! The model is built by E0 from the same documents and the default load options of `core`, and
//! a handle's model hash is read from its integrity checks document, so no test needs an item
//! of the supported surface that exposes the internal model.

#![cfg(test)]
#![allow(
    dead_code,
    reason = "each test file uses a different part of the shared helpers"
)]

use menura_contracts::Sha256Hash;
use menura_contracts::types::audit_record;
use menura_core::{Dialect, Handle, LoadOptions, integrity_checks};
use menura_e0_load::load_model;
use menura_model::internal_model::InternalModel;

/// The internal model E0 builds from `model` against `catalog_schema`, with the default load
/// options of `core`.
pub(crate) fn internal_model(
    model: impl AsRef<[u8]>,
    catalog_schema: impl AsRef<[u8]>,
) -> InternalModel {
    let options = LoadOptions::default();
    let stage_options = audit_record::LoadOptions {
        grant_authenticated_to_all: options.grant_authenticated_to_all,
        ossie_format: options.ossie_format,
        namespace: options.namespace,
        model_name: options.model_name,
        data_source: options.data_source,
    };
    load_model(model.as_ref(), catalog_schema.as_ref(), &stage_options)
        .unwrap()
        .model
}

/// The model hash of `handle`, as its integrity checks document states it.
pub(crate) fn model_hash(handle: &Handle) -> Sha256Hash {
    integrity_checks(handle, Dialect::Duckdb)
        .unwrap()
        .model_hash
}

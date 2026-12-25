//! Pure, deterministic orchestration of the compilation stages.
//!
//! The public functions are those of architecture section 3.5 that exist in this version:
//! [`validate`], [`load`], [`with_state`], [`compile`], [`explain`], [`describe`],
//! [`integrity_checks`], [`dependencies`], [`diff`] and [`migrate`], with [`compile_request`] and
//! [`explain_request`] for a compile request that also names the result binding;
//! [`build_producer`] gives the producer every output of this build writes. Their inputs are the contract documents as bytes; their outputs are
//! contract documents and the immutable [`Handle`] (ARC-5.1).
//!
//! # Supported surface
//!
//! The supported Rust surface of Menura is the set of items this crate exports at its root
//! (CON-6.6), and nothing else: every other public item of any crate is internal and may change
//! in any release. No item of the surface exposes the internal model. A change that breaks an
//! item of the surface is made only in a Menura major version. Every struct and enum of the
//! surface, and every one its fields, variants and signatures name, is `#[non_exhaustive]`, so
//! that a minor version can add a member (CON-6.6a): code outside Menura builds the options from
//! their `Default` and sets their fields, builds the parts of a contract document with their
//! `new` constructors, and matches an enum with a wildcard arm. The items are:
//!
//! - Functions: [`validate`], [`load`], [`with_state`], [`compile`], [`compile_request`],
//!   [`explain`], [`explain_request`], [`describe`], [`integrity_checks`], [`dependencies`],
//!   [`diff`], [`migrate`], [`build_producer`], [`audit_record_json`], [`dependencies_json`],
//!   [`description_json`], [`diff_json`], [`document_json`], [`integrity_checks_json`],
//!   [`migration_report_json`], [`plan_json`], [`check_audit_record`], [`parse_compile_options`],
//!   [`parse_compile_request`], [`parse_dialect`] and [`parse_load_options`].
//! - Handle, options and results: [`Handle`], [`LoadOptions`], [`LoadOptionsError`],
//!   [`CompileOptions`], [`CompileOptionsError`], [`CompileRequest`], [`Compilation`],
//!   [`CompileResult`], [`DescribeResult`] and [`OutputError`].
//! - Contract documents and their parts: [`AuditRecordDocument`], [`OssieFormat`],
//!   [`CatalogSchemaDocument`], [`CatalogStateDocument`], [`Dialect`], [`ResultBinding`],
//!   [`CompileErrorContract`], [`CompileErrorDocument`], [`CompiledPlanDocument`], [`Diagnostic`],
//!   [`DiagnosticLocation`], [`FilterOperator`], [`FilterTerm`], [`InputDocument`], [`ChangeKind`],
//!   [`ElementDependencies`], [`MetricDependencies`], [`ModelChange`],
//!   [`ModelDependenciesDocument`], [`ModelDiffDocument`], [`AiContext`], [`AmbiguousPath`],
//!   [`DescribedDataset`], [`DescribedField`], [`DescribedMetric`], [`IntegrityChecksDocument`],
//!   [`MetricKind`], [`ModelDescriptionDocument`], [`MigrationChange`],
//!   [`MigrationReportDocument`] and [`MigrationRule`].
//! - Command-line usage: [`Argument`], [`CommandName`], [`UsageError`] and [`UsageReason`].
//!
//! # Example
//!
//! ```
//! use menura_core::{CompileErrorContract, LoadOptions, load};
//!
//! let error = load(b"version: \"0.1.1\"", b"{}", None, &LoadOptions::default()).unwrap_err();
//! assert_eq!(error.contract, CompileErrorContract::CompileError);
//! ```

#![forbid(unsafe_code)]

mod audit;
mod cache_key;
mod catalog_state;
mod compile;
mod compile_options;
mod dependencies;
mod describe;
mod dialect_name;
mod dialect_sql;
mod explain;
mod explanation;
mod filter_terms;
mod handle;
mod integrity_checks;
mod json;
mod json_form;
mod lineage;
mod load;
mod load_options;
mod migrate;
mod nested;
mod ordered_text;
mod passed_document;
mod plan_document;
mod planned_query;
mod planning;
mod policy_check;
mod producer;
mod request;
mod request_calls;
mod result_json;
mod stop;
mod usage;

pub use compile::{Compilation, CompileResult, compile};
pub use compile_options::{CompileOptions, CompileOptionsError};
pub use dependencies::{dependencies, diff};
pub use describe::{DescribeResult, describe};
pub use explain::explain;
pub use handle::Handle;
pub use integrity_checks::integrity_checks;
pub use json::{
    OutputError, audit_record_json, dependencies_json, description_json, diff_json, document_json,
    integrity_checks_json, migration_report_json, plan_json,
};
pub use load::{load, validate, with_state};
pub use load_options::{LoadOptions, LoadOptionsError};
pub use menura_contracts::types::audit_record::{AuditRecordDocument, OssieFormat};
pub use menura_contracts::types::catalog::{CatalogSchemaDocument, CatalogStateDocument};
pub use menura_contracts::types::common::{Dialect, ResultBinding};
pub use menura_contracts::types::compiled_plan::{
    CompileErrorContract, CompileErrorDocument, CompiledPlanDocument, Diagnostic,
    DiagnosticLocation, FilterOperator, FilterTerm, InputDocument,
};
pub use menura_contracts::types::dependencies::{
    ChangeKind, ElementDependencies, MetricDependencies, ModelChange, ModelDependenciesDocument,
    ModelDiffDocument,
};
pub use menura_contracts::types::descriptions::{
    AiContext, AmbiguousPath, DescribedDataset, DescribedField, DescribedMetric,
    IntegrityChecksDocument, MetricKind, ModelDescriptionDocument,
};
pub use menura_contracts::types::migration_report::{
    MigrationChange, MigrationReportDocument, MigrationRule,
};
pub use migrate::migrate;
pub use producer::build_producer;
pub use request::CompileRequest;
pub use request_calls::{compile_request, explain_request};
pub use usage::{
    Argument, CommandName, UsageError, UsageReason, check_audit_record, parse_compile_options,
    parse_compile_request, parse_dialect, parse_load_options,
};

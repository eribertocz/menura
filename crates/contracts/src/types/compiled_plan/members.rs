//! The members of the compiled plan and compile error documents, from which they are built outside
//! this crate (CON-6.6).

use super::{
    CacheKey, CompileErrorContract, CompileErrorDocument, CompiledPlanContract,
    CompiledPlanDocument, Diagnostic, FilterTerm, Limits, Lineage, ResultColumn,
};
use crate::contract::ContractVersion;
use crate::types::common::{Decision, Dialect, Parameter, Producer};

/// The members of [`CompiledPlanDocument`], to build one outside this crate. The document is
/// `#[non_exhaustive]` so that a minor version can add a member (CON-6.6).
#[derive(Debug, Clone)]
pub struct CompiledPlanMembers {
    /// `menura.compiled_plan` or `menura.explanation`, or a former name (CON-0.5).
    pub contract: CompiledPlanContract,
    /// Contract version.
    pub contract_version: ContractVersion,
    /// Compiler and specification versions.
    pub producer: Producer,
    /// Target dialect.
    pub dialect: Dialect,
    /// Logical source name.
    pub data_source: String,
    /// One SQL statement.
    pub sql: String,
    /// Bound parameters, by position.
    pub parameters: Vec<Parameter>,
    /// Output columns, in the query tree's column order.
    pub result_schema: Vec<ResultColumn>,
    /// Cache key (PLN-3).
    pub cache_key: CacheKey,
    /// Suggested limits.
    pub limits: Limits,
    /// One entry per output column (PLN-4).
    pub lineage: Vec<Lineage>,
    /// The comparisons of the query's filters against values (PLN-9). The compiler always
    /// writes it, `[]` when the query has no term (PLN-9.5); `None` only for a document read
    /// without it, such as one before contract version 1.5.0.
    pub filter_terms: Option<Vec<FilterTerm>>,
    /// Every decision with its stage and reason.
    pub explanation: Vec<Decision>,
    /// Non-blocking diagnostics.
    pub warnings: Vec<Diagnostic>,
}

impl From<CompiledPlanMembers> for CompiledPlanDocument {
    fn from(members: CompiledPlanMembers) -> Self {
        let CompiledPlanMembers {
            contract,
            contract_version,
            producer,
            dialect,
            data_source,
            sql,
            parameters,
            result_schema,
            cache_key,
            limits,
            lineage,
            filter_terms,
            explanation,
            warnings,
        } = members;
        Self {
            contract,
            contract_version,
            producer,
            dialect,
            data_source,
            sql,
            parameters,
            result_schema,
            cache_key,
            limits,
            lineage,
            filter_terms,
            explanation,
            warnings,
        }
    }
}

/// The members of [`CompileErrorDocument`], to build one outside this crate. The document is
/// `#[non_exhaustive]` so that a minor version can add a member (CON-6.6).
#[derive(Debug, Clone)]
pub struct CompileErrorMembers {
    /// `menura.compile_error` or `menura.validation_report`, or a former name (CON-0.5).
    pub contract: CompileErrorContract,
    /// Contract version.
    pub contract_version: ContractVersion,
    /// Errors; the first follows the precedence of E2-5 or E0-4.3.
    pub errors: Vec<Diagnostic>,
    /// Diagnostics gathered before the failure.
    pub warnings: Vec<Diagnostic>,
}

impl From<CompileErrorMembers> for CompileErrorDocument {
    fn from(members: CompileErrorMembers) -> Self {
        let CompileErrorMembers {
            contract,
            contract_version,
            errors,
            warnings,
        } = members;
        Self {
            contract,
            contract_version,
            errors,
            warnings,
        }
    }
}

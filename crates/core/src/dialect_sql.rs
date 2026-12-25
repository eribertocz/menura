//! The SQL of a plan in the target dialect (E6-3.1, E6-7): the one place of `core` that
//! chooses the dialect of the generator, `generator-duckdb` or `generator-clickhouse`, and
//! calls the generator through the dialect interface (E6-1).

use menura_contracts::types::catalog::CatalogSchemaDocument;
use menura_contracts::types::common::{Dialect, Parameter};
use menura_contracts::types::compiled_plan::ResultColumn;
use menura_contracts::types::descriptions::CheckParameter;
use menura_generator::{
    CheckInputs, GenerateError, QueryInputs, generate_check_sql, generate_periodic_check_sql,
    generate_snapshot_check_sql, generate_temporal_orphans_check_sql, generate_validity_check_sql,
};
use menura_generator_clickhouse::ClickHouse;
use menura_generator_duckdb::DuckDb;
use menura_model::internal_model::InternalModel;
use menura_representations::bound_query::BoundQuery;
use menura_representations::catalog_index::CatalogIndex;
use menura_representations::check_shapes::{
    PeriodicCheck, SnapshotCheck, TemporalOrphansCheck, ValidityCheck,
};
use menura_representations::logical_plan::PlanNode;
use menura_security::AdmittedSecurityContext;

use crate::compile::InternalError;
use crate::filter_terms::{ComparisonBindings, FilterBindings, SideBindings};
use crate::handle::Handle;
use crate::stop::Stop;

/// The SQL of a query plan, its bound parameters and its result schema (PLN-1).
pub(crate) struct QuerySql {
    /// One read-only statement in the dialect.
    pub(crate) sql: String,
    /// The bound parameters, by position.
    pub(crate) parameters: Vec<Parameter>,
    /// The output columns, in output order.
    pub(crate) result_schema: Vec<ResultColumn>,
    pub(crate) filter_bindings: Vec<FilterBindings>,
}

/// The SQL of an integrity check and the parameters it binds (CHK-2, CHK-7.1).
pub(crate) struct CheckSql {
    /// One read-only statement in the dialect.
    pub(crate) sql: String,
    /// The parameters by position: values the compiler fixed and slots the pipeline binds.
    pub(crate) parameters: Vec<CheckParameter>,
}

/// What a generator reads besides the plan: the admitted catalog schema and the model.
#[derive(Clone, Copy)]
pub(crate) struct Sources<'input> {
    /// The admitted catalog schema.
    pub(crate) catalog: &'input CatalogSchemaDocument,
    /// The internal model.
    pub(crate) model: &'input InternalModel,
}

/// What the generator of a query reads besides the plan: the admitted catalog schema, its
/// index built once per handle (R12), and the model.
#[derive(Clone, Copy)]
pub(crate) struct QuerySources<'input> {
    /// The admitted catalog schema.
    pub(crate) catalog: &'input CatalogSchemaDocument,
    /// Its relations and their columns, indexed once per handle.
    pub(crate) catalog_index: &'input CatalogIndex,
    /// The internal model.
    pub(crate) model: &'input InternalModel,
}

impl<'input> QuerySources<'input> {
    /// What the generator of a query reads from `handle`.
    pub(crate) fn of(handle: &'input Handle) -> Self {
        Self {
            catalog: handle.catalog_schema(),
            catalog_index: handle.catalog_index(),
            model: handle.model(),
        }
    }
}

/// The shape of an integrity check, as both generators take it (CHK-4.2, CHK-6.3–CHK-6.5,
/// VAL-2.16a).
pub(crate) enum CheckShape<'plan> {
    /// A check that is one logical plan.
    Plan(&'plan PlanNode),
    /// The `population` check with `mode: validity`.
    Validity(ValidityCheck<'plan>),
    /// The `population` check with `mode: periodic`.
    Periodic(PeriodicCheck<'plan>),
    /// The `semi_additive` check.
    Snapshot(SnapshotCheck<'plan>),
    /// The `temporal_orphans` check.
    TemporalOrphans(TemporalOrphansCheck<'plan>),
}

/// The generator of `dialect`: its implementation of the dialect interface (E6-1).
fn generator(dialect: Dialect) -> &'static dyn menura_generator::Dialect {
    match dialect {
        Dialect::Duckdb => &DuckDb,
        Dialect::Clickhouse | _ => &ClickHouse,
    }
}

/// The SQL of `plan`, the optimized plan of `query`, in `dialect`, for the user of `security`.
///
/// # Errors
///
/// `E6-01` or `E_UNSUPPORTED_QUERY` when the dialect cannot express the query (E6-7.1,
/// E6-7.12, E6-7.17); an [`InternalError`] of stage `E6` for any other error of the
/// generator.
pub(crate) fn query_sql(
    dialect: Dialect,
    plan: &PlanNode,
    sources: QuerySources<'_>,
    query: &BoundQuery,
    security: &AdmittedSecurityContext,
) -> Result<QuerySql, Stop> {
    let generator = generator(dialect);
    let inputs = QueryInputs {
        catalog: sources.catalog,
        catalog_index: sources.catalog_index,
        model: sources.model,
        query,
        security,
    };
    menura_generator::generate_sql(generator, plan, inputs)
        .map(|generated| QuerySql {
            sql: generated.sql,
            parameters: generated.parameters,
            result_schema: generated.result_schema,
            filter_bindings: generated
                .filter_bindings
                .into_iter()
                .map(filter_bindings)
                .collect(),
        })
        .map_err(|error| stop(generator, &error))
}

/// What the generator recorded for one query-filter predicate (PLN-9.3).
fn filter_bindings(recorded: menura_generator::FilterBindings) -> FilterBindings {
    FilterBindings {
        origin: recorded.origin,
        comparisons: recorded
            .comparisons
            .into_iter()
            .map(|comparison| ComparisonBindings {
                sides: comparison
                    .sides
                    .into_iter()
                    .map(|side| SideBindings {
                        positions: side.positions,
                        inlined: side.inlined,
                    })
                    .collect(),
            })
            .collect(),
    }
}

/// The SQL of the integrity check of `shape` in `dialect` (CHK-4.2, E6-7.11).
///
/// # Errors
///
/// As [`query_sql`].
pub(crate) fn check_sql(
    dialect: Dialect,
    shape: &CheckShape<'_>,
    sources: Sources<'_>,
) -> Result<CheckSql, Stop> {
    let generator = generator(dialect);
    let inputs = CheckInputs {
        catalog: sources.catalog,
        model: sources.model,
    };
    let generated = match shape {
        CheckShape::Plan(plan) => {
            generate_check_sql(generator, plan, sources.catalog, sources.model)
        }
        CheckShape::Validity(check) => generate_validity_check_sql(generator, check, inputs),
        CheckShape::Periodic(check) => generate_periodic_check_sql(generator, check, inputs),
        CheckShape::Snapshot(check) => generate_snapshot_check_sql(generator, check, inputs),
        CheckShape::TemporalOrphans(check) => {
            generate_temporal_orphans_check_sql(generator, check, inputs)
        }
    };
    generated
        .map(|generated| CheckSql {
            sql: generated.sql,
            parameters: generated.parameters,
        })
        .map_err(|error| stop(generator, &error))
}

/// The stop of a generator error: its diagnostic when the dialect reports it (`E6-01`,
/// `E_UNSUPPORTED_QUERY`), any other error as a defect of E6 (PLN-5.1a).
fn stop(generator: &dyn menura_generator::Dialect, error: &GenerateError) -> Stop {
    match error.to_diagnostic(generator) {
        Some(diagnostic) => diagnostic.into(),
        None => InternalError::new("E6", format!("{error:?}")).into(),
    }
}

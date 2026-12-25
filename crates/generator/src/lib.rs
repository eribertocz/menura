//! Stage E6, dialect-neutral part: generates the SQL of an optimized plan through the dialect
//! interface (S4, E6-3.1).
//!
//! [`generate_sql`] writes one read-only statement with one common table expression per plan
//! node, in plan order (E6-4.1, E6-4.4), binds every query and security value as a positional
//! parameter (E6-4.2) and builds the result schema (PLN-1). [`generate_check_sql`] writes the
//! query of an integrity check from its logical plan with the same steps (CHK-4.2, E6-6.2).
//!
//! The walk of the plan, the steps it writes, the parameters, the select items and the one E6
//! error type live here; every spelling of the dialect (quoting aside, which E6-4.3 fixes for
//! every dialect), its type names, functions, casts, truncations, NULL handling and the checks
//! it makes before any SQL is written are behind [`Dialect`], which each dialect crate
//! implements. This crate mentions no dialect.

#![forbid(unsafe_code)]

mod additivity_error;
mod attribute_types;
mod body;
mod catalog_index;
mod check;
mod comparison_trace;
mod concatenate;
mod condition_join;
mod coverage;
mod day;
mod deduplicate;
mod diagnostic;
pub mod dialect;
mod distinct;
mod error;
mod expression;
mod filter;
mod full_join;
mod identifiers;
mod join;
mod join_keys;
mod lookup;
mod ordered_rows;
mod output;
mod parameters;
mod period_range;
mod periods;
mod plan_walk;
mod population;
mod rank;
mod relation_join;
mod result_schema;
mod scan;
mod semi_join;
mod set_operation;
mod shifted_filter;
mod single_expression;
mod snapshot;
mod source_columns;
mod steps;
mod stitch;
mod temporal_join;
mod temporal_semi_join;
mod to_date;
mod typed_columns;
mod values;
pub mod walk;
mod window;
mod window_functions;

pub use additivity_error::AdditivityCondition;
pub use attribute_types::attribute_logical_type;
pub use check::{
    CheckInputs, GeneratedCheckSql, PeriodicCheck, SnapshotCheck, SnapshotTime,
    TemporalOrphansCheck, ValidityCheck, VersionRange, generate_check_sql,
    generate_periodic_check_sql, generate_snapshot_check_sql, generate_temporal_orphans_check_sql,
    generate_validity_check_sql,
};
pub use comparison_trace::{ComparisonBindings, FilterBindings, SideBindings};
pub use dialect::{
    Dialect, DialectCalendar, DialectChecks, DialectExpressions, DialectStatements, DialectTypes,
    DialectValues, ToDateSeries,
};
pub use error::{GenerateError, InvariantViolation};
pub use expression::{Columns, Environment, ExpressionWriter, Literals, parenthesized};
pub use identifiers::{Source, classify_source, quote};
pub use join_keys::{KeySide, key_equality, null_safe_key_equality};
pub use output::GeneratedSql;
pub use parameters::SharedValue;
pub use relation_join::is_join_condition;
pub use single_expression::{ExpressionInputs, WrittenExpression, write_expression};
pub use values::{
    attribute_value, date_text, decimal_text, float_text, integer_text, is_big_integer,
    literal_value, time_text, timestamp_text,
};

use menura_contracts::types::catalog::CatalogSchemaDocument;
use menura_model::expression::Expression;
use menura_model::internal_model::InternalModel;
use menura_representations::bound_query::BoundQuery;
use menura_representations::catalog_index::CatalogIndex;
use menura_representations::logical_plan::{Operation, PlanNode};
use menura_security::AdmittedSecurityContext;

use crate::body::{SelectBody, statement, text_items};
use crate::catalog_index::CatalogView;
use crate::steps::StepWriter;

/// The node the final `SELECT` reads: the input of a root `Project` that keeps some columns of
/// ordered rows under their names, the hidden columns of a block (SQN-4.2), so that the
/// final `SELECT` restates the order of those rows; `plan` itself otherwise.
fn last_step(plan: &PlanNode) -> &PlanNode {
    let Operation::Project { input, expressions } = plan.operation() else {
        return plan;
    };
    let ordered = matches!(
        input.operation(),
        Operation::Sort { .. } | Operation::Limit { .. }
    );
    let kept = expressions.iter().all(|named| {
        matches!(&named.expression, Expression::Reference(reference)
            if reference.qualifier.is_none() && reference.name.text() == named.name.as_str())
    });
    if ordered && kept { input } else { plan }
}

/// What the SQL of a query plan reads besides the plan: the admitted catalog schema, its index
/// ([`CatalogIndex::new`] of the schema, built once per loaded model), the model, the bound
/// query and the admitted security context of its user.
#[derive(Clone, Copy)]
pub struct QueryInputs<'input> {
    /// The admitted catalog schema.
    pub catalog: &'input CatalogSchemaDocument,
    /// Its relations and their columns, indexed once per loaded model.
    pub catalog_index: &'input CatalogIndex,
    /// The internal model.
    pub model: &'input InternalModel,
    /// The bound query the plan answers.
    pub query: &'input BoundQuery,
    /// The admitted security context of the user.
    pub security: &'input AdmittedSecurityContext,
}

/// Generates the SQL of `plan`, the optimized plan of the query of `inputs`, in `dialect`.
///
/// The plan follows the 0.3.0 conventions: a `Scan` projects fields of its dataset by name,
/// every other node reads the columns of its input by unqualified reference, the literals of a
/// node from the query are query values, and those of a node from the model are constants.
///
/// # Errors
///
/// What [`DialectChecks::check_query`] reports before any SQL is written (`E6-01`, E6-7.1,
/// E6-7.12); otherwise a [`GenerateError::Invariant`] when the input breaks the contract of
/// the stages before E6, such as a node outside the 0.3.0 slice (VS-1) or a `source` without a
/// catalog relation; then what [`DialectChecks::check_result`] reports once the SQL is written
/// (`E_UNSUPPORTED_QUERY`, E6-7.17).
pub fn generate_sql(
    dialect: &dyn Dialect,
    plan: &PlanNode,
    inputs: QueryInputs<'_>,
) -> Result<GeneratedSql, GenerateError> {
    let QueryInputs {
        catalog,
        catalog_index,
        model,
        query,
        security,
    } = inputs;
    dialect.check_query(plan, query, model, catalog)?;
    let environment = Environment {
        dialect,
        catalog: CatalogView::indexed(catalog, catalog_index),
        model,
        security: Some(security),
        time: Some(query.time()),
    };
    let mut writer = StepWriter::pruning(&environment, plan);
    let written = writer.write(last_step(plan))?;
    let result_schema = result_schema::result_schema(dialect, plan, query)?;
    let last = SelectBody {
        items: text_items(result_schema::output_items(plan, query)),
        from: written.name,
        clauses: written.ordering.into_iter().collect(),
    };
    dialect.check_result(query)?;
    let filter_bindings = writer.parameters.take_filter_bindings();
    Ok(GeneratedSql {
        sql: statement(dialect, &writer.steps, &last),
        parameters: writer.parameters.into_list(),
        result_schema,
        filter_bindings,
    })
}

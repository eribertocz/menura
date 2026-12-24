//! The SQL of one model expression outside a plan, over the columns of one schema: the entry
//! the dialect crates test their expression spellings through (E6-4.4–E6-4.10).

use menura_contracts::types::catalog::CatalogSchemaDocument;
use menura_contracts::types::common::Parameter;
use menura_model::expression::Expression;
use menura_model::internal_model::{DivisionByZero, InternalModel, NormalizedName};
use menura_representations::logical_plan::OutputSchema;
use menura_representations::origin::Origin;
use menura_representations::time::QueryTime;
use menura_security::AdmittedSecurityContext;

use crate::catalog_index::CatalogView;
use crate::dialect::Dialect;
use crate::error::GenerateError;
use crate::expression::{Columns, Environment, ExpressionWriter};

use crate::parameters::Parameters;

/// What one expression reads: the model and catalog, the user and query time when there are
/// some, the columns its references name, where it comes from, and the derived metric whose
/// formula it is, with that metric's `on_division_by_zero` (DER-3.1).
#[derive(Debug, Clone, Copy)]
pub struct ExpressionInputs<'input> {
    /// The admitted catalog schema.
    pub catalog: &'input CatalogSchemaDocument,
    /// The internal model.
    pub model: &'input InternalModel,
    /// The admitted security context, for attribute values.
    pub security: Option<&'input AdmittedSecurityContext>,
    /// The query time settings.
    pub time: Option<&'input QueryTime>,
    /// The columns the references of the expression name.
    pub columns: &'input OutputSchema,
    /// Where the expression comes from: a query value is a parameter, a model value a literal
    /// (E6-4.11).
    pub origin: &'input Origin,
    /// The derived metric whose formula the expression is, if any.
    pub derived_metric: Option<(&'input NormalizedName, DivisionByZero)>,
}

/// The SQL of one expression and the parameters it binds, in order.
#[derive(Debug, Clone, PartialEq)]
pub struct WrittenExpression {
    /// The SQL text.
    pub sql: String,
    /// The bound parameters (E6-4.2).
    pub parameters: Vec<Parameter>,
}

/// Writes `expression` in `dialect` over `inputs`.
///
/// # Errors
///
/// A [`GenerateError`] when the expression breaks the contract of the stages before E6, or
/// needs a value the dialect cannot express (E6-7.12).
pub fn write_expression(
    dialect: &dyn Dialect,
    inputs: ExpressionInputs<'_>,
    expression: &Expression,
) -> Result<WrittenExpression, GenerateError> {
    let environment = Environment {
        dialect,
        catalog: CatalogView::new(inputs.catalog),
        model: inputs.model,
        security: inputs.security,
        time: inputs.time,
    };
    let mut parameters = Parameters::default();
    let mut writer = ExpressionWriter::new(
        &environment,
        Columns::Input(inputs.columns),
        inputs.origin,
        &mut parameters,
    );
    if let Some((metric, rule)) = inputs.derived_metric {
        writer = writer.in_derived_metric(metric, rule);
    }
    let sql = writer.write(expression)?;
    Ok(WrittenExpression {
        sql,
        parameters: parameters.into_list(),
    })
}

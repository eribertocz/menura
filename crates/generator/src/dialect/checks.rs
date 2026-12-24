//! What a dialect cannot express, checked before any SQL is written (E6-7.1, E6-7.12,
//! E6-7.17). A dialect that expresses every input keeps the defaults, which accept it.

use menura_contracts::types::catalog::CatalogSchemaDocument;
use menura_contracts::types::common::LogicalType;
use menura_model::internal_model::{InternalModel, NormalizedName, OpenEnd};
use menura_representations::bound_query::BoundQuery;
use menura_representations::logical_plan::{OutputSchema, PlanNode, PopulationRule};

use crate::error::GenerateError;

/// The checks of a dialect on its inputs.
///
/// # Errors
///
/// Each method returns the [`GenerateError`] of the first input the dialect cannot express.
pub trait DialectChecks {
    /// Checks the query plan `plan` of `query` before its SQL is written.
    ///
    /// # Errors
    ///
    /// [`GenerateError`] when the dialect cannot express what is checked.
    fn check_query(
        &self,
        _plan: &PlanNode,
        _query: &BoundQuery,
        _model: &InternalModel,
        _catalog: &CatalogSchemaDocument,
    ) -> Result<(), GenerateError> {
        Ok(())
    }

    /// Checks `query` once its SQL is written.
    ///
    /// # Errors
    ///
    /// [`GenerateError`] when the dialect cannot express what is checked.
    fn check_result(&self, _query: &BoundQuery) -> Result<(), GenerateError> {
        Ok(())
    }

    /// Checks the plans of an integrity check over the model.
    ///
    /// # Errors
    ///
    /// [`GenerateError`] when the dialect cannot express what is checked.
    fn check_model_plans(
        &self,
        _plans: &[&PlanNode],
        _model: &InternalModel,
        _catalog: &CatalogSchemaDocument,
    ) -> Result<(), GenerateError> {
        Ok(())
    }

    /// Checks the `open_end` of a `valid_to` of `logical_type` in `dataset`.
    ///
    /// # Errors
    ///
    /// [`GenerateError`] when the dialect cannot express what is checked.
    fn check_open_end(
        &self,
        _open_end: Option<&OpenEnd>,
        _logical_type: Option<&LogicalType>,
        _dataset: &NormalizedName,
        _model: &InternalModel,
    ) -> Result<(), GenerateError> {
        Ok(())
    }

    /// Checks the open end of the population `rule` over the rows `rows` of `dataset`.
    ///
    /// # Errors
    ///
    /// [`GenerateError`] when the dialect cannot express what is checked.
    fn check_rule_open_end(
        &self,
        _rule: &PopulationRule,
        _rows: &OutputSchema,
        _dataset: &NormalizedName,
        _model: &InternalModel,
    ) -> Result<(), GenerateError> {
        Ok(())
    }
}

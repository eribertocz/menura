//! The handle `load` returns and `with_state` derives (ARC-5.1).

use std::sync::Arc;

use menura_contracts::types::catalog::{CatalogSchemaDocument, CatalogStateDocument};
use menura_contracts::types::compiled_plan::Diagnostic;
use menura_e4_plan::PlanIndex;
use menura_model::explanation::ExplanationEntry;
use menura_model::internal_model::{Dataset, InternalModel};
use menura_security::AuthorizationIndex;

use crate::catalog_state::StateAdmission;
use crate::load_options::LoadOptions;
use crate::passed_document::PassedDocument;
use menura_representations::catalog_index::CatalogIndex;

/// A loaded model: immutable (ARC-5.1). A new model means `load`; a new catalog state means
/// `with_state`, which shares the loaded model instead of reloading it.
#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub struct Handle {
    loaded: Arc<Loaded>,
    catalog_state: Option<CatalogStateDocument>,
    state_warning: Option<Diagnostic>,
    passed_state: Option<PassedDocument>,
}

/// What `load` produced once and every handle derived from it shares.
#[derive(Debug, PartialEq, Eq)]
struct Loaded {
    model: InternalModel,
    /// What authorization reads from the model, whoever the user is, built once (R12).
    authorization_index: AuthorizationIndex,
    /// What E4 reads from the model whatever the query, indexed once (R12).
    plan_index: PlanIndex,
    /// The relations of the admitted catalog schema and their columns, indexed once (R12).
    catalog_index: CatalogIndex,
    catalog_schema: CatalogSchemaDocument,
    passed_schema: PassedDocument,
    options: LoadOptions,
    warnings: Vec<Diagnostic>,
    explanation: Vec<ExplanationEntry>,
}

/// What `load` produced, for [`Handle::new`].
pub(crate) struct LoadedParts {
    /// The internal model.
    pub(crate) model: InternalModel,
    /// The admitted catalog schema.
    pub(crate) catalog_schema: CatalogSchemaDocument,
    /// The catalog schema as passed (PLN-6.3).
    pub(crate) passed_schema: PassedDocument,
    /// The load options.
    pub(crate) options: LoadOptions,
    /// The load warnings.
    pub(crate) warnings: Vec<Diagnostic>,
    /// The decisions E0 recorded for the explanation.
    pub(crate) explanation: Vec<ExplanationEntry>,
}

impl Handle {
    /// A handle without catalog state.
    pub(crate) fn new(parts: LoadedParts) -> Self {
        Self {
            loaded: Arc::new(Loaded {
                authorization_index: AuthorizationIndex::new(&parts.model),
                plan_index: PlanIndex::new(&parts.model),
                catalog_index: CatalogIndex::new(&parts.catalog_schema),
                model: parts.model,
                catalog_schema: parts.catalog_schema,
                passed_schema: parts.passed_schema,
                options: parts.options,
                warnings: parts.warnings,
                explanation: parts.explanation,
            }),
            catalog_state: None,
            state_warning: None,
            passed_state: None,
        }
    }

    /// The same loaded model with the admitted catalog state, or without state when it was
    /// ignored (ARC-5.2), and with the state's warning. `passed` is the state as passed, even
    /// when it is ignored (PLN-6.3).
    pub(crate) fn with_catalog_state(
        &self,
        admission: StateAdmission,
        passed: PassedDocument,
    ) -> Self {
        Self {
            loaded: Arc::clone(&self.loaded),
            catalog_state: admission.state,
            state_warning: admission.warning,
            passed_state: Some(passed),
        }
    }

    /// The internal model (E0H). Crate-private: no item of the supported surface exposes the
    /// internal model (CON-6.6).
    /// The same handle over a copy of its model with `datasets` added, for one block of a
    /// query that reads nested queries as virtual datasets (SQN-4.6). Its indexes are built
    /// again from the copy; its catalog schema and state are the same.
    pub(crate) fn with_datasets(&self, datasets: Vec<Dataset>) -> Self {
        let model = &self.loaded.model;
        let mut parts = model.parts().clone();
        parts.datasets.extend(datasets);
        parts
            .datasets
            .sort_by(|left, right| left.name.cmp(&right.name));
        let model = InternalModel::new(parts, model.hash().clone())
            .with_declared_names(model.declared_names().clone());
        let handle = Self::new(LoadedParts {
            model,
            catalog_schema: self.loaded.catalog_schema.clone(),
            passed_schema: self.loaded.passed_schema.clone(),
            options: self.loaded.options.clone(),
            warnings: self.loaded.warnings.clone(),
            explanation: Vec::new(),
        });
        Self {
            catalog_state: self.catalog_state.clone(),
            ..handle
        }
    }

    #[must_use]
    pub(crate) fn model(&self) -> &InternalModel {
        &self.loaded.model
    }

    /// What authorization reads from the model, whoever the user is: built once by `load`
    /// and shared by every compilation of the handle (R12).
    pub(crate) fn authorization_index(&self) -> &AuthorizationIndex {
        &self.loaded.authorization_index
    }

    /// What E4 reads from the model whatever the query: indexed once by `load` and shared by
    /// every plan of the handle (R12).
    pub(crate) fn plan_index(&self) -> &PlanIndex {
        &self.loaded.plan_index
    }

    /// The relations of the admitted catalog schema and their columns: indexed once by
    /// `load` and shared by every lineage of the handle (R12).
    pub(crate) fn catalog_index(&self) -> &CatalogIndex {
        &self.loaded.catalog_index
    }

    /// The admitted catalog schema the model was loaded against.
    #[must_use]
    pub fn catalog_schema(&self) -> &CatalogSchemaDocument {
        &self.loaded.catalog_schema
    }

    /// The admitted catalog state, or `None` when none was given or it was ignored (ARC-5.2).
    #[must_use]
    pub fn catalog_state(&self) -> Option<&CatalogStateDocument> {
        self.catalog_state.as_ref()
    }

    /// The load options the model was loaded with.
    #[must_use]
    pub fn load_options(&self) -> &LoadOptions {
        &self.loaded.options
    }

    /// The catalog schema as passed to `load` (PLN-6.3).
    pub(crate) fn passed_schema(&self) -> &PassedDocument {
        &self.loaded.passed_schema
    }

    /// The catalog state as passed, even when it was ignored, or `None` when none was passed
    /// (PLN-6.3).
    pub(crate) fn passed_state(&self) -> Option<&PassedDocument> {
        self.passed_state.as_ref()
    }

    /// The decisions E0 recorded for the explanation of every plan (DEV-4, PLN-7.3).
    pub(crate) fn explanation(&self) -> &[ExplanationEntry] {
        &self.loaded.explanation
    }

    /// The load warnings (a catalog schema's `WCAT-05` first, then those of E0-4.3), then the
    /// warning of the catalog state: `WCAT-01` to `WCAT-04` for an ignored state, or `WCAT-05`
    /// for an admitted state with the former contract name (CON-0.5).
    pub fn warnings(&self) -> impl Iterator<Item = &Diagnostic> {
        self.loaded.warnings.iter().chain(&self.state_warning)
    }
}

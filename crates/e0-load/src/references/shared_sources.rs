//! `W0C-42`: two datasets that are not summaries read the same `source` and are protected
//! differently (SCY-3.1a, SCY-5.1.8).
//!
//! Protection belongs to the dataset, so one of two datasets over the same `source` can open
//! the rows or columns the other protects. The comparison itself is the `security` crate's
//! (S5); this check gathers, for each dataset, its access as E0.c resolved it, the source
//! columns of the fields its `access.fields` names, and its row policies.

use std::collections::BTreeSet;

use menura_contracts::normalize_unquoted_identifier;
use menura_contracts::types::catalog::CatalogSchemaDocument;
use menura_security::{DatasetAccess, DatasetProtection, RowPolicyProtection};

use super::scope::Scope;
use super::walk::references;
use crate::extensions::security::resolution::ResolvedAccess;
use crate::extensions::summaries::SummaryDatasets;
use crate::extensions::{ExtensionCode, ExtensionDiagnostic, Extensions};
use crate::hashing::HashMap;
use crate::names::Name;
use crate::outline::{DatasetOutline, LocatedSource, outline};
use crate::pointer::JsonPointer;
use crate::structure::Structure;

/// What the shared-source check reads besides the model: what E0.c read, the access every
/// dataset is read with (SCY-5.1.7, DEV-4), and the summaries, which are never compared.
pub(crate) struct ProtectionInputs<'inputs> {
    /// The declarations E0.c read.
    pub(crate) extensions: &'inputs Extensions,
    /// The access every dataset is read with.
    pub(crate) access: &'inputs ResolvedAccess,
    /// The summary datasets of the model.
    pub(crate) summaries: &'inputs SummaryDatasets,
}

/// One `W0C-42` for each dataset, after the first in document order, that reads the same
/// `source` text as an earlier dataset and is protected differently from the first dataset
/// with that `source`. Each is located at the dataset's `source` and names the first dataset.
/// Summaries are never compared (SCY-5.1.8).
pub(crate) fn shared_source_warnings(
    structure: &Structure<'_>,
    catalog: &CatalogSchemaDocument,
    inputs: &ProtectionInputs<'_>,
) -> Vec<ExtensionDiagnostic> {
    let model = outline(
        structure.semantic_model.node,
        &structure.semantic_model.pointer,
    );
    let scope = Scope::new(&model, catalog, &structure.expressions);
    let declarations = Declarations::new(inputs);
    let mut first_by_source: HashMap<&str, (&DatasetOutline<'_>, DatasetProtection<String>)> =
        HashMap::default();
    let mut warnings = Vec::new();
    for dataset in &model.datasets {
        if inputs.summaries.contains(&dataset.pointer) {
            continue;
        }
        let Some(source) = &dataset.source else {
            continue;
        };
        let protection = declarations.protection(&scope, dataset);
        match first_by_source.get(source.text.as_ref()) {
            Some((first, first_protection)) if *first_protection != protection => {
                warnings.push(warning(source, dataset, first));
            }
            Some(_) => {}
            None => {
                first_by_source.insert(source.text.as_ref(), (dataset, protection));
            }
        }
    }
    warnings
}

/// The access and row policies of every dataset, indexed once by dataset pointer.
struct Declarations<'inputs> {
    /// The access each dataset is read with; a dataset absent from it has none.
    accesses: HashMap<&'inputs JsonPointer, &'inputs DatasetAccess>,
    /// The row policies of each dataset, in document order.
    policies: HashMap<&'inputs JsonPointer, Vec<RowPolicyProtection>>,
}

impl<'inputs> Declarations<'inputs> {
    /// Indexes the resolved access and the row policies of `inputs`.
    fn new(inputs: &ProtectionInputs<'inputs>) -> Self {
        let accesses = inputs
            .access
            .datasets
            .iter()
            .filter_map(|item| Some((&item.dataset, item.access.as_ref()?)))
            .collect();
        let mut policies: HashMap<&JsonPointer, Vec<RowPolicyProtection>> = HashMap::default();
        for policy in &inputs.extensions.security.policies {
            policies
                .entry(&policy.dataset)
                .or_default()
                .push(RowPolicyProtection::new(
                    &policy.condition,
                    policy.roles.as_deref(),
                    policy.exempt_roles.as_deref(),
                ));
        }
        Self { accesses, policies }
    }

    /// The protection of `dataset`: its resolved access, the source columns of its fields, and
    /// its row policies in document order.
    fn protection(
        &self,
        scope: &Scope<'_, '_>,
        dataset: &DatasetOutline<'_>,
    ) -> DatasetProtection<String> {
        DatasetProtection::new(
            self.accesses.get(&dataset.pointer).copied(),
            |name| field_columns(scope, dataset, name),
            self.policies
                .get(&dataset.pointer)
                .cloned()
                .unwrap_or_default(),
        )
    }
}

/// The source columns the field `name` of `dataset` reads, after the upper-case mapping of
/// E0D-1.1, which identifies one column of the catalog relation (E0D-1.5). A field whose
/// expression cannot be used reads none.
fn field_columns(
    scope: &Scope<'_, '_>,
    dataset: &DatasetOutline<'_>,
    name: &str,
) -> BTreeSet<String> {
    let Some(tree) = dataset
        .field(&Name::declared(name))
        .and_then(|field| scope.tree(&field.pointer))
    else {
        return BTreeSet::new();
    };
    // A field expression reads source columns by their bare name only (E0D-3); a qualified
    // reference is outside the accepted subset (`E0F-02`, E0D-3.4) and names no source column.
    references(tree)
        .into_iter()
        .filter(|reference| reference.qualifier.is_none())
        .map(|reference| normalize_unquoted_identifier(reference.name.text()))
        .collect()
}

/// The `W0C-42` of `dataset`, at its `source`, naming `first`.
fn warning(
    source: &LocatedSource<'_>,
    dataset: &DatasetOutline<'_>,
    first: &DatasetOutline<'_>,
) -> ExtensionDiagnostic {
    ExtensionDiagnostic {
        code: ExtensionCode::SharedSource,
        pointer: source.pointer.clone(),
        location: source.location,
        message: format!(
            "the dataset `{}` reads the same `source` as `{}` and is protected differently; one of them opens rows or columns the other protects",
            written_name(dataset),
            written_name(first)
        ),
    }
}

/// The name of `dataset` as written; empty when it has none.
fn written_name<'document>(dataset: &DatasetOutline<'document>) -> &'document str {
    dataset.name.as_ref().map_or("", |name| name.written.text)
}

#[cfg(test)]
mod tests;

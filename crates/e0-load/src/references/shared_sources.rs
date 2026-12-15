//! `W0C-42`: two datasets that are not summaries read the same `source` and are protected
//! differently (SCY-3.1a, SCY-5.1.8).
//!
//! Protection belongs to the dataset, so one of two datasets over the same `source` can open
//! the rows or columns the other protects. The comparison itself is the `security` crate's
//! (S5); this check gathers, for each dataset, its access as E0.c resolved it, the source
//! columns of the fields its `access.fields` names, and its row policies.

use std::collections::{BTreeSet, HashMap};

use menura_contracts::normalize_unquoted_identifier;
use menura_contracts::types::catalog::CatalogSchemaDocument;
use menura_security::{DatasetAccess, DatasetProtection, RowPolicyProtection};

use super::scope::Scope;
use super::walk::references;
use crate::extensions::security::resolution::ResolvedAccess;
use crate::extensions::summaries::SummaryDatasets;
use crate::extensions::{ExtensionCode, ExtensionDiagnostic, Extensions};
use crate::names::Name;
use crate::outline::{DatasetOutline, LocatedText, outline};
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
    let mut first_by_source: HashMap<&str, (&DatasetOutline<'_>, DatasetProtection<String>)> =
        HashMap::new();
    let mut warnings = Vec::new();
    for dataset in &model.datasets {
        if inputs.summaries.contains(&dataset.pointer) {
            continue;
        }
        let Some(source) = &dataset.source else {
            continue;
        };
        let protection = protection(&scope, dataset, inputs);
        match first_by_source.get(source.text) {
            Some((first, first_protection)) if *first_protection != protection => {
                warnings.push(warning(source, dataset, first));
            }
            Some(_) => {}
            None => {
                first_by_source.insert(source.text, (dataset, protection));
            }
        }
    }
    warnings
}

/// The protection of `dataset`: its resolved access, the source columns of its fields, and its
/// row policies in document order.
fn protection(
    scope: &Scope<'_, '_>,
    dataset: &DatasetOutline<'_>,
    inputs: &ProtectionInputs<'_>,
) -> DatasetProtection<String> {
    let access: Option<&DatasetAccess> = inputs
        .access
        .datasets
        .iter()
        .find(|item| item.dataset == dataset.pointer)
        .and_then(|item| item.access.as_ref());
    let row_policies = inputs
        .extensions
        .security
        .policies
        .iter()
        .filter(|policy| policy.dataset == dataset.pointer)
        .map(|policy| {
            RowPolicyProtection::new(
                &policy.condition,
                policy.roles.as_deref(),
                policy.exempt_roles.as_deref(),
            )
        })
        .collect();
    DatasetProtection::new(
        access,
        |name| field_columns(scope, dataset, name),
        row_policies,
    )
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
    references(tree)
        .into_iter()
        .filter(|reference| reference.qualifier.is_none())
        .map(|reference| normalize_unquoted_identifier(reference.name.text()))
        .collect()
}

/// The `W0C-42` of `dataset`, at its `source`, naming `first`.
fn warning(
    source: &LocatedText<'_>,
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

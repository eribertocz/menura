//! `E0C-85`: the unit of a field or metric on a numeric element only (BIZ-3.3, BIZ-6.1.3),
//! against the types E0.f found.
//!
//! An element E0.f gave no logical type is not checked (POP-4.5); an element with a type is
//! checked even if a later substage makes it unusable (E0.g, E0.h).

use std::collections::HashMap;

use menura_contracts::types::common::LogicalType;

use super::output::Typing;
use crate::extensions::business::{BUSINESS, UNIT};
use crate::extensions::{ExtensionCode, ExtensionDiagnostic, Extensions, ObjectKind};
use crate::pointer::JsonPointer;
use menura_expressions::typing::{Typed, describe};

/// Checks the logical type of every field and metric of `extensions` whose `business` has a
/// `unit`, with the types of `typing` and of `derived_typing` (derived, context and window
/// metrics).
///
/// # Errors
///
/// Returns one `E0C-85` per element whose logical type is not of kind `integer`, `decimal`
/// or `float`, at the `data` member of its entry (E0C-2.6), in document order. It rejects the
/// model (BIZ-6.1.4).
pub(crate) fn check_units(
    typing: &Typing,
    derived_typing: &Typing,
    extensions: &Extensions,
) -> Result<(), Vec<ExtensionDiagnostic>> {
    let element_types: HashMap<&JsonPointer, &Typed> = typing
        .elements
        .iter()
        .chain(&derived_typing.elements)
        .map(|element| (&element.pointer, &element.typed))
        .collect();
    let errors: Vec<ExtensionDiagnostic> = extensions
        .entries
        .iter()
        .filter(|entry| entry.object != ObjectKind::Dataset)
        .filter(|entry| {
            entry
                .extensions
                .get(BUSINESS)
                .is_some_and(|business| business.get(UNIT).is_some())
        })
        .filter_map(|entry| {
            let typed = element_types.get(&entry.object_pointer)?;
            (!is_numeric(typed.logical()?)).then(|| ExtensionDiagnostic {
                code: ExtensionCode::NonNumericUnit,
                pointer: entry.data_pointer.clone(),
                location: entry.location,
                message: format!(
                    "the {} has a `business.unit`, but its logical type {} is not of kind \
                     integer, decimal or float",
                    entry.object.as_str(),
                    describe(&typed.value_type)
                ),
            })
        })
        .collect();
    if errors.is_empty() {
        Ok(())
    } else {
        Err(errors)
    }
}

/// Whether `logical` has kind `integer`, `decimal` or `float` (BIZ-3.3).
fn is_numeric(logical: &LogicalType) -> bool {
    matches!(
        logical,
        LogicalType::Integer { .. } | LogicalType::Decimal { .. } | LogicalType::Float { .. }
    )
}

#[cfg(test)]
mod tests;

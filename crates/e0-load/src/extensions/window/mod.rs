//! The `window` extension, in E0.c: the shape of every declaration (WIN-8.1.1: `E0C-02`,
//! `E0C-03`, `E0C-76`) and a window metric with an `additivity` extension (`E0C-36`).
//!
//! `window` is valid on model metrics only, not on a dataset metric of the development format
//! (`E0C-05`), which the common rules check (E0C-2.3). A window is read as a
//! [`ContextDeclaration`] whose modifier is [`Modifier::Window`], so that E0.d to E0.g check
//! context and window metrics together, each with the codes of its own chapter: the base in
//! E0.d (`E0C-74`, `E0C-77`, `E0C-78`), the time dimension in E0.e and E0.f (`E0C-75`), and the
//! metric graph in E0.f (`E0C-34`, WIN-8.1.2).

mod declaration;

use super::ExtensionDiagnostic;
use super::context::{ContextDeclaration, Modifier};
use super::diagnostic::ExtensionCode;
use super::output::OwnEntry;
use super::problems::{Problems, report};
use declaration::read_window;

/// The extension key of window metrics (MDL-2, WIN-2).
pub(crate) const WINDOW: &str = "window";

/// The extension key of additivity, which a window metric may not have (WIN-8.1.1).
const ADDITIVITY: &str = "additivity";

/// The window declarations of a model and the E0.c diagnostics about them.
#[derive(Debug, Default)]
pub(crate) struct Windows {
    /// Every declaration without problems, in document order.
    pub(crate) declarations: Vec<ContextDeclaration>,
    /// At most one diagnostic per code and entry, in document order then by code.
    pub(crate) errors: Vec<ExtensionDiagnostic>,
}

/// Reads the `window` of every entry of `entries`, which are in document order.
pub(crate) fn validate_window(entries: &[OwnEntry]) -> Windows {
    let mut found = Windows::default();
    for entry in entries {
        let Some(value) = entry.extensions.get(WINDOW) else {
            continue;
        };
        let mut problems = Problems::new();
        let declaration = read_window(value, &mut problems);
        if entry.extensions.contains_key(ADDITIVITY) {
            problems.push((
                ExtensionCode::DerivedAdditivity,
                "a window metric has no additivity of its own; it is non-additive (WIN-8.1.4)"
                    .to_owned(),
            ));
        }
        if let (Some((base, window)), true) = (declaration, problems.is_empty()) {
            found.declarations.push(ContextDeclaration {
                metric: entry.object_pointer.clone(),
                data: entry.data_pointer.clone(),
                location: entry.location,
                base,
                modifier: Modifier::Window(window),
            });
        }
        found.errors.extend(report(entry, problems));
    }
    found
}

#[cfg(test)]
mod tests;

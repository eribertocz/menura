//! The diagnostic of an E6 error in the compile error document (PLN-5): its code and location
//! are the same in every dialect; its message names the dialect, so the dialect writes it.

use menura_contracts::types::compiled_plan::{Diagnostic, DiagnosticLocation, InputDocument};
use menura_representations::origin::Origin;

use crate::dialect::Dialect;
use crate::error::GenerateError;

impl GenerateError {
    /// The diagnostic of the compile error document (PLN-5): `E6-01` at its field, metric or
    /// dataset, in the query or the model, or `E_UNSUPPORTED_QUERY` at the later of two equal
    /// output names (E6-7.17), with the message `dialect` writes for it; `None` for an internal
    /// error, and for an error `dialect` writes no message for.
    #[must_use]
    pub fn to_diagnostic(&self, dialect: &dyn Dialect) -> Option<Diagnostic> {
        let code = match self {
            Self::InexpressibleType { .. }
            | Self::InexpressibleSource { .. }
            | Self::InexpressibleJoin { .. } => "E6-01",
            Self::EqualOutputNames { .. } => "E_UNSUPPORTED_QUERY",
            Self::Invariant { .. } => return None,
        };
        let message = dialect.error_message(self)?;
        Some(Diagnostic::new(
            code,
            message,
            Some(diagnostic_location(self.origin())),
        ))
    }
}

/// The location of the diagnostic of an error at `origin`, in the query or the model.
fn diagnostic_location(origin: &Origin) -> DiagnosticLocation {
    match origin {
        Origin::Query(location) => {
            let position = location.position();
            DiagnosticLocation::with_position(
                InputDocument::Query,
                location.pointer().to_owned(),
                position.and_then(|position| u64::try_from(position.line()).ok()),
                position.and_then(|position| u64::try_from(position.column()).ok()),
            )
        }
        Origin::Model(location) => DiagnosticLocation::with_position(
            InputDocument::Model,
            location.pointer.clone(),
            u64::try_from(location.line).ok(),
            u64::try_from(location.column).ok(),
        ),
    }
}

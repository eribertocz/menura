//! The dialect interface of E6 (E6-1): what each SQL dialect spells its own way, behind one
//! trait, so that the walk of the plan, the parameters, the steps and the checks are written
//! once. A dialect crate implements every part; the dialect-neutral code calls only these
//! methods, never a dialect crate.
//!
//! The interface is split by concern, one trait per file: the type names and casts, the
//! constants, the statement pieces and join shapes, the calendar, the expressions, and the
//! checks of what the dialect can express. [`Dialect`] gathers them.

mod calendar;
mod checks;
mod expressions;
mod statements;
mod types;
mod values;

pub use calendar::{DialectCalendar, ToDateSeries};
pub use checks::DialectChecks;
pub use expressions::DialectExpressions;
pub use statements::DialectStatements;
pub use types::DialectTypes;
pub use values::DialectValues;

/// A SQL dialect that E6 generates for (E6-1): every part of the interface.
pub trait Dialect:
    DialectTypes
    + DialectValues
    + DialectStatements
    + DialectCalendar
    + DialectExpressions
    + DialectChecks
{
}

impl<T> Dialect for T where
    T: DialectTypes
        + DialectValues
        + DialectStatements
        + DialectCalendar
        + DialectExpressions
        + DialectChecks
{
}

//! Stage E1: parses a query document into the query tree (E1-1).
//!
//! The crate exports only the stage functions, [`parse_query`] and
//! [`parse_query_with_binding`], their result type,
//! [`ParsedQuery`], its error and warning types, [`ParseError`] and [`ParseWarning`] (S9), and
//! [`time_zone_database_version`], the version of the bundled time-zone database (E6-5.5).

#![forbid(unsafe_code)]

mod aliases;
mod envelope;
mod error;
mod filters;
mod grouping_extension;
mod pointer;
mod rankings;
mod reference_time;
mod references;
mod sql;
mod stage;
mod time_zone;
mod time_zone_database;
mod tree;
mod warnings;

pub use error::{ParseError, ParseErrorCode, ParseWarning, ParseWarningCode};
pub use stage::{ParsedQuery, parse_query, parse_query_with_binding};
pub use time_zone_database::time_zone_database_version;

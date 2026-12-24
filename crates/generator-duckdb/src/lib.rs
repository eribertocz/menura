//! Stage E6 for `DuckDB`: the `DuckDB` dialect of the generator (E6-5).
//!
//! The walk of the plan, the parameters, the steps and the checks live in `menura-generator`;
//! this crate holds only what `DuckDB` spells its own way, behind [`DuckDb`], the
//! implementation of [`Dialect`] (E6-3.2). [`generate_sql`] writes one read-only statement with
//! one common table expression per plan node (E6-4.1, E6-4.4); [`generate_check_sql`] writes the
//! query of an integrity check with the same steps (CHK-4.2). The population, semi-additive and
//! temporal-orphans checks are written by the functions of `menura-generator` with [`DuckDb`].

#![forbid(unsafe_code)]

mod calendar;
mod check_types;
mod dialect;
mod expression;
mod generate;
mod instant;
#[cfg(test)]
mod join_key_tests;
mod statements;
mod types;
mod values;

pub use check_types::check_column_type;
pub use dialect::DuckDb;
pub use generate::{generate_check_sql, generate_sql};
pub use menura_generator::{
    CheckInputs, ComparisonBindings, Dialect, FilterBindings, GenerateError, GeneratedCheckSql,
    GeneratedSql, InvariantViolation, PeriodicCheck, SideBindings, SnapshotCheck, SnapshotTime,
    TemporalOrphansCheck, ValidityCheck, VersionRange,
};

//! Stage E6 for `ClickHouse`: the `ClickHouse` dialect of the generator (E6-7).
//!
//! The walk of the plan, the parameters, the steps and the checks live in `menura-generator`;
//! this crate holds only what `ClickHouse` spells its own way, behind [`ClickHouse`], the
//! implementation of [`Dialect`] (E6-3.2). [`generate_sql`] writes one read-only statement with
//! one common table expression per plan node (E6-4.1, E6-4.4), binds every query and security
//! value as a typed parameter `{pn:<type>}` (E6-4.2, E6-7.3), ends with the `SETTINGS` clause
//! of E6-7.8 and builds the result schema (PLN-1) with the `ClickHouse` type names of E6-7.2.
//! [`generate_check_sql`] and [`generate_snapshot_check_sql`] write the query of an integrity
//! check with the same steps (CHK-4.2, E6-7.11); the population and temporal-orphans checks are
//! written by the functions of `menura-generator` with [`ClickHouse`].
//!
//! Before any SQL is written, a plan that scans a relation `source` of three or more parts
//! stops with `E6-01` (E6-7.1); then a plan that reads or returns a `time`, an `interval` or a
//! `timestamp` without time zone stops with `E6-01` (E6-7.12).
//!
//! The `SETTINGS` clause fixes these settings, the full list of E6-7.8:
//!
//! | Setting | Value |
//! |---|---|
//! | `join_use_nulls` | `1` |
//! | `transform_null_in` | `0` |
//! | `prefer_column_name_to_alias` | `1` |
//! | `enable_positional_arguments` | `1` |
//! | `short_circuit_function_evaluation` | `'force_enable'` |
//! | `enable_extended_results_for_datetime_functions` | `1` |
//! | `aggregate_functions_null_for_empty` | `1` |
//! | `decimal_check_overflow` | `1` |
//! | `use_variant_as_common_type` | `0` |
//!
//! The reason for each is documented with the clause, in the `settings` module.

#![forbid(unsafe_code)]

#[cfg(test)]
mod additivity_tests;
mod calendar;
mod dialect;
mod equal_names;
mod expressible;
mod expression;
mod generate;
#[cfg(test)]
mod join_key_tests;
mod messages;
mod null_safe;
mod ordering;
mod raise;
mod settings;
mod statements;
mod types;
mod values;

pub use dialect::ClickHouse;
pub use generate::{generate_check_sql, generate_snapshot_check_sql, generate_sql};
pub use menura_generator::{
    CheckInputs, ComparisonBindings, Dialect, FilterBindings, GenerateError, GeneratedCheckSql,
    GeneratedSql, InvariantViolation, PeriodicCheck, SideBindings, SnapshotCheck, SnapshotTime,
    TemporalOrphansCheck, ValidityCheck, VersionRange,
};

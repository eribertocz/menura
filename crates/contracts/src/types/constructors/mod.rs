//! Constructors of the contract types that are `#[non_exhaustive]` (CON-6.6a), for code outside
//! this crate. Each takes the members its schema requires; an optional member is set afterwards
//! through its public field.

mod audit_record;
mod capabilities;
mod catalog;
mod common;
mod compiled_plan;
mod dependencies;
mod descriptions;
mod integrity_checks;
mod migration_report;

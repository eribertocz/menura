//! The name of each operation of a plan node, for the logical plan tests (E4-3).

use super::Operation;

/// The name of `operation`, as the E4-3 table writes it.
pub(super) fn kind_of(operation: &Operation) -> &'static str {
    match operation {
        Operation::Scan { .. } => "Scan",
        Operation::Join { .. } => "Join",
        Operation::RelationJoin { .. } => "RelationJoin",
        Operation::Filter { .. } => "Filter",
        Operation::ShiftedFilter { .. } => "ShiftedFilter",
        Operation::SemiJoin(_) => "SemiJoin",
        Operation::RowPolicy(_) => "RowPolicy",
        Operation::Deduplicate { .. } => "Deduplicate",
        Operation::Aggregate { .. } => "Aggregate",
        Operation::Population { .. } => "Population",
        Operation::Periods { .. } => "Periods",
        Operation::Snapshot { .. } => "Snapshot",
        Operation::Stitch { .. } => "Stitch",
        Operation::Concatenate { .. } => "Concatenate",
        Operation::SetOperation { .. } => "SetOperation",
        Operation::Distinct { .. } => "Distinct",
        Operation::WindowFunctions { .. } => "WindowFunctions",
        Operation::Lookup { .. } => "Lookup",
        Operation::ToDate { .. } => "ToDate",
        Operation::Window { .. } => "Window",
        Operation::Project { .. } => "Project",
        Operation::Rank { .. } => "Rank",
        Operation::Sort { .. } => "Sort",
        Operation::Limit { .. } => "Limit",
        Operation::PeriodRange { .. } => "PeriodRange",
        Operation::FullJoin { .. } => "FullJoin",
    }
}

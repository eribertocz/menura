//! Data types passed between compilation stages (S9).

#![forbid(unsafe_code)]

pub mod bound_query;
pub mod catalog_index;
#[cfg(test)]
mod catalog_index_tests;
pub mod check_shapes;
pub mod columns;
pub mod grouping;
pub mod logical_plan;
pub mod names;
pub mod non_empty;
pub mod origin;
pub mod paths;
pub mod query_tree;
pub mod result_names;
pub mod time;

#[cfg(test)]
mod test_support;
#[cfg(test)]
mod tests;

//! The wide-table extension `grouping_sets` as written (SQG-9.1): its sets of output names,
//! which E2 matches to the dimension outputs (SQG-9.2, SQG-9.4).

use crate::names::OutputName;
use crate::origin::QueryLocation;

/// A name of a set of `grouping_sets`, as written (SQG-9.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuerySetName {
    /// The output name it names, as written.
    pub output: OutputName,
    /// Where it is written.
    pub origin: QueryLocation,
}

/// The extension `grouping_sets` as written (SQG-9.1).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QueryGroupingSets {
    /// The sets, in the order written, each with its names in the order written.
    pub sets: Vec<Vec<QuerySetName>>,
    /// Where `sets` is written: the location of the bound on their number (SQG-9.4).
    pub sets_origin: QueryLocation,
    /// Where the extension is written (SQG-9.4, SQG-9.7).
    pub origin: QueryLocation,
}

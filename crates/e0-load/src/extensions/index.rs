//! The entries and declarations of [`super::Extensions`] indexed by the pointer of their
//! object, so that each lookup costs log n instead of a scan of the model (R13).

use super::derived::DerivedDeclaration;
use super::output::OwnEntry;
use super::temporal::TemporalDeclaration;
use crate::pointer::JsonPointer;
use crate::pointer_positions::PointerPositions;

/// Positions in the lists of [`super::Extensions`], by the pointer of their object.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct ExtensionIndex {
    /// The position of the entry of ours of each object, by object pointer.
    entries: PointerPositions,
    /// The position of the derived-metric declaration of each metric.
    derived: PointerPositions,
    /// The position of the temporal declaration of each relationship.
    temporal: PointerPositions,
}

impl ExtensionIndex {
    /// The index of `entries`, `derived` and `temporal`.
    pub(crate) fn new(
        entries: &[OwnEntry],
        derived: &[DerivedDeclaration],
        temporal: &[TemporalDeclaration],
    ) -> Self {
        Self {
            entries: PointerPositions::of(entries.iter().map(|entry| &entry.object_pointer)),
            derived: PointerPositions::of(derived.iter().map(|declaration| &declaration.metric)),
            temporal: PointerPositions::of(
                temporal.iter().map(|declaration| &declaration.relationship),
            ),
        }
    }

    /// The position of the entry of ours of the object at `pointer`.
    pub(crate) fn entry(&self, pointer: &JsonPointer) -> Option<usize> {
        self.entries.position(pointer)
    }

    /// The position of the derived-metric declaration of the metric at `metric`.
    pub(crate) fn derived(&self, metric: &JsonPointer) -> Option<usize> {
        self.derived.position(metric)
    }

    /// The position of the temporal declaration of the relationship at `relationship`.
    pub(crate) fn temporal(&self, relationship: &JsonPointer) -> Option<usize> {
        self.temporal.position(relationship)
    }
}

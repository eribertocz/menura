//! The positions of the items of a list by their JSON Pointer, so that finding the item at a
//! pointer costs log n instead of a scan of the list (R13).

use std::collections::BTreeMap;

use crate::pointer::JsonPointer;

/// The position of the first item at each pointer of a list.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct PointerPositions(BTreeMap<JsonPointer, usize>);

impl PointerPositions {
    /// The positions of `pointers`, the pointers of the items of a list in list order. When
    /// two items share a pointer, the first is the one found, as a scan from the start finds
    /// it.
    pub(crate) fn of<'items>(pointers: impl Iterator<Item = &'items JsonPointer>) -> Self {
        let mut positions = BTreeMap::new();
        for (position, pointer) in pointers.enumerate() {
            positions.entry(pointer.clone()).or_insert(position);
        }
        Self(positions)
    }

    /// The position of the first item at `pointer`.
    pub(crate) fn position(&self, pointer: &JsonPointer) -> Option<usize> {
        self.0.get(pointer).copied()
    }
}

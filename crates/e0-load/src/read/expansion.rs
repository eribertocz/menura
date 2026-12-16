//! The bound on alias expansion (E0A-2.4): the nodes that aliases add to the tree total at
//! most 1,000,000, and the expanded tree is nested at most 1,000 levels deep.
//!
//! Aliases share the constructed anchored node, so building the tree never copies it; the
//! nodes an alias adds are counted when it is expanded, by walking the anchored node without
//! recursion, and the walk stops as soon as a bound is passed. Every walk counts nodes that
//! are added to the total, so the work of all walks stays within the bound.

use super::error::{ReadError, ReadErrorCode};
use super::tree::{Location, Node, Value};

/// The most nodes that aliases may add to the tree.
const MAXIMUM_ADDED_NODES: usize = 1_000_000;

/// The deepest level a node of the expanded tree may have; the root is at level 1.
const MAXIMUM_NESTING: usize = 1_000;

/// The nodes the aliases of a document have added so far.
#[derive(Debug, Default)]
pub(crate) struct ExpansionBudget {
    added: usize,
}

impl ExpansionBudget {
    /// Records the expansion of an alias at `level` of the tree, written at `location`, into
    /// `target`: a scalar, sequence or mapping counts once for every place it appears in
    /// `target`, as `target` is constructed.
    ///
    /// # Errors
    ///
    /// `E0A-02` at `location` when the nodes added in total pass the bound, or when a node of
    /// the expansion is deeper than the nesting bound.
    pub(crate) fn expand(
        &mut self,
        target: &Node,
        level: usize,
        location: Location,
    ) -> Result<(), ReadError> {
        let remaining = MAXIMUM_ADDED_NODES.saturating_sub(self.added);
        let highest = (MAXIMUM_NESTING + 1).saturating_sub(level);
        let mut counted = 0;
        let mut pending = vec![(target, 1)];
        while let Some((node, height)) = pending.pop() {
            counted += 1;
            if counted > remaining {
                return Err(too_many_nodes(location));
            }
            if height > highest {
                return Err(too_deep(location));
            }
            match &node.value {
                Value::Sequence(items) => {
                    pending.extend(items.iter().map(|item| (item, height + 1)));
                }
                Value::Mapping(entries) => {
                    for entry in entries.iter() {
                        pending.push((&entry.key, height + 1));
                        pending.push((&entry.value, height + 1));
                    }
                }
                _ => {}
            }
        }
        self.added += counted;
        Ok(())
    }
}

fn too_many_nodes(location: Location) -> ReadError {
    ReadError::new(
        ReadErrorCode::Unparsable,
        location,
        format!("the aliases of the document add more than {MAXIMUM_ADDED_NODES} nodes"),
    )
}

fn too_deep(location: Location) -> ReadError {
    ReadError::new(
        ReadErrorCode::Unparsable,
        location,
        format!("the alias nests the document deeper than {MAXIMUM_NESTING} levels"),
    )
}

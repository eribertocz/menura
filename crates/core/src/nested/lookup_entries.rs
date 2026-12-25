//! The explanation of a block with scalar subqueries. Each subquery is attached to the rows of
//! its block through a join to its virtual relation, under an internal alias; that join is how
//! the plan reads the subquery's `Lookup` (SQN-4.8), not a join of the query, so the entries it
//! alone adds are left out: its `SQJ-4.2` entry and, in a block without a written join, the
//! deduplication entries of E4 and E5. The block keeps its `SQN-4.8` entries.

use menura_e2_bind::{NestedBlock, VirtualKind};
use menura_model::explanation::{ExplanationEntry, Subject};

/// `entries`, the explanation of `block`, without those its scalar subqueries' joins add.
pub(super) fn without_lookup_joins(
    entries: Vec<ExplanationEntry>,
    block: &NestedBlock,
) -> Vec<ExplanationEntry> {
    let lookups: Vec<String> = block
        .relations
        .iter()
        .filter(|relation| matches!(relation.kind, VirtualKind::Subquery { .. }))
        .filter_map(|relation| {
            block
                .tree
                .joins()
                .iter()
                .find(|join| join.relation.dataset.text() == relation.dataset.as_str())
                .and_then(|join| join.relation.alias.as_ref())
                .map(|alias| alias.text().to_owned())
        })
        .collect();
    if lookups.is_empty() {
        return entries;
    }
    let written_joins = block.tree.joins().len().saturating_sub(lookups.len());
    entries
        .into_iter()
        .filter(|entry| {
            let lookup_join = entry.code == "SQJ-4.2"
                && matches!(&entry.subject, Subject::Relation(name) if lookups.contains(name));
            let deduplication = written_joins == 0 && matches!(entry.code, "E4-4.0e" | "E5-3.2");
            !lookup_join && !deduplication
        })
        .collect()
}

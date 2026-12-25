//! The measure columns of a block (SQN-1.4).

use menura_representations::columns::OutputColumn;
use menura_representations::query_tree::{QueryDimensionKind, QueryReference};

use super::block::Block;
use super::hidden::is_unaggregated;
use crate::authorized_query::ResolvedName;
use crate::resolver::{NameScope, Position, RelationScope, Resolver};

/// Whether each column of `block` is a measure column: a bare reference, optionally renamed,
/// that names a metric exposed on a model relation of the block (SQN-1.4). Only an
/// unaggregated block has measure columns: in an aggregated block, binding reports a bare
/// metric as `E_METRIC_IN_DIMENSIONS`. The block's
/// pass-through relations are substituted, so a measure column of one is such a reference
/// already (SQN-3.3); a virtual relation carries no measure (SQN-4.6). A reference that names
/// no metric is a value column here: binding reports what it names.
pub(super) fn measure_columns(block: &Block, resolver: &mut Resolver<'_>) -> Vec<bool> {
    if !is_unaggregated(block) {
        return vec![false; block.columns.len()];
    }
    let relations =
        std::iter::once(&block.relation).chain(block.joins.iter().map(|join| &join.relation));
    let scopes: Vec<Option<RelationScope>> = relations
        .map(|relation| resolver.relation(relation))
        .collect();
    block
        .columns
        .iter()
        .map(|column| match column {
            OutputColumn::Dimension(dimension) => match &dimension.kind {
                QueryDimensionKind::Field { reference } => {
                    names_metric(reference, &scopes, resolver)
                }
                QueryDimensionKind::Expression(_) => false,
            },
            OutputColumn::Metric(_) => false,
        })
        .collect()
}

/// Whether `reference` names a metric through the relations `scopes`, `None` for a relation
/// that is not a model relation of the model.
fn names_metric(
    reference: &QueryReference,
    scopes: &[Option<RelationScope>],
    resolver: &mut Resolver<'_>,
) -> bool {
    let found = if let [Some(scope)] = scopes {
        resolver.scoped_reference(NameScope::Relation(scope), reference, Position::Field)
    } else {
        let known: Vec<RelationScope> = scopes.iter().flatten().cloned().collect();
        resolver.scoped_reference(NameScope::Relations(&known), reference, Position::Field)
    };
    matches!(found, Some(ResolvedName::Metric(_)))
}

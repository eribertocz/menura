//! The hidden columns of a block: the `AGG(…)` terms of `ORDER BY` and `HAVING` that no item
//! returns, and the `GROUP BY` entries `HAVING` reads, evaluated like any other column and
//! never returned (SQN-4.2, SQN-4.3).

use menura_model::explanation::ExplanationEntry;
use menura_model::expression::{Expression, Identifier, Reference};
use menura_representations::columns::OutputColumn;
use menura_representations::names::OutputName;
use menura_representations::query_tree::{
    QueryDimension, QueryDimensionKind, QueryMetric, QueryMetricKind,
};

use super::block::{Block, expression_reference, query_reference};
use super::{HavingFilter, NestedBlock, VirtualRelation};
use crate::walk::for_each_node_mut;

/// Whether `block` is unaggregated: no `GROUP BY`, `HAVING`, aggregate or `AGG(…)` term
/// (SQN-1.3), as E1 found.
pub(super) fn is_unaggregated(block: &Block) -> bool {
    block.unaggregated
}

/// The block to bind of `block`, which reads `relations`, with its explanation `entries`: a
/// nested query keeps its `ORDER BY` only with `LIMIT`, which E4 applies (SQN-2.7); its hidden
/// terms and `HAVING` follow its visible columns.
pub(super) fn finished(
    mut block: Block,
    relations: Vec<VirtualRelation>,
    entries: Vec<ExplanationEntry>,
    nested: bool,
) -> NestedBlock {
    let unaggregated = is_unaggregated(&block);
    let distinct = block.distinct;
    let nested_limit = if nested { block.limit.take() } else { None };
    if nested && nested_limit.is_none() {
        block.order.clear();
        block.hidden.clear();
        block.hidden_dimensions.clear();
    }
    let visible = block.columns.len();
    let hidden = std::mem::take(&mut block.hidden);
    block
        .columns
        .extend(hidden.into_iter().map(OutputColumn::Metric));
    let hidden_dimensions = std::mem::take(&mut block.hidden_dimensions);
    block
        .columns
        .extend(hidden_dimensions.into_iter().map(OutputColumn::Dimension));
    let having = block.having.take().map(|having| {
        let mut predicate = having.expression;
        hide_having_terms(&mut block, &mut predicate);
        HavingFilter {
            predicate,
            origin: having.origin,
        }
    });
    NestedBlock {
        tree: block.into_tree(),
        visible,
        having,
        nested_limit,
        unaggregated,
        distinct,
        relations,
        entries,
    }
}

/// `predicate`, a `HAVING` condition of `block`, with each `AGG(…)` term and each reference
/// replaced by a reference to the output name of a column of `block`: a visible dimension
/// with the same expression, or else a new hidden column.
fn hide_having_terms(block: &mut Block, predicate: &mut Expression) {
    for_each_node_mut(predicate, &mut |node| match node {
        Expression::MetricAggregate(reference) => {
            let name = hidden_name(block, "having");
            if let Some(written) = query_reference(reference) {
                block.columns.push(OutputColumn::Metric(QueryMetric {
                    kind: QueryMetricKind::Reference(written),
                    output_name: name.clone(),
                    origin: block.relation.origin.clone(),
                    literal_origins: Vec::new(),
                }));
            }
            *node = output_reference(&name);
            false
        }
        Expression::Reference(reference) => {
            let name = same_dimension(block, reference).unwrap_or_else(|| {
                let name = hidden_name(block, "having_key");
                block.columns.push(OutputColumn::Dimension(QueryDimension {
                    kind: QueryDimensionKind::Expression(Expression::Reference(reference.clone())),
                    output_name: name.clone(),
                    origin: block.relation.origin.clone(),
                }));
                name
            });
            *node = output_reference(&name);
            false
        }
        _ => true,
    });
}

/// The output name of a dimension of `block` whose item is `reference`.
fn same_dimension(block: &Block, reference: &Reference) -> Option<OutputName> {
    block.columns.iter().find_map(|column| {
        let OutputColumn::Dimension(dimension) = column else {
            return None;
        };
        let same = match &dimension.kind {
            QueryDimensionKind::Field { reference: written } => {
                expression_reference(written).as_ref() == Some(reference)
            }
            QueryDimensionKind::Expression(Expression::Reference(written)) => written == reference,
            QueryDimensionKind::Expression(_) => false,
        };
        same.then(|| dimension.output_name.clone())
    })
}

/// A new hidden output name of `kind`, numbered after the columns of `block`.
fn hidden_name(block: &Block, kind: &str) -> OutputName {
    OutputName::new(&format!(
        "menura.{kind}_{}",
        block.columns.len().saturating_add(1)
    ))
}

/// The reference to the output column `name`.
pub(super) fn output_reference(name: &OutputName) -> Expression {
    match Identifier::delimited(name.as_str()) {
        Some(identifier) => Expression::Reference(Reference {
            qualifier: None,
            name: identifier,
        }),
        None => Expression::Literal(menura_model::expression::Literal::Null),
    }
}

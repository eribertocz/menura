//! The scalar subqueries of a block, each read through a virtual relation: its block grouped
//! by its correlation keys, joined on them, or cross joined when it has none (SQN-3.5,
//! SQN-4.8, SQN-7.2).

use menura_contracts::normalize_unquoted_identifier;
use menura_model::expression::{BinaryOperator, Expression, Identifier, Reference};
use menura_representations::columns::OutputColumn;
use menura_representations::names::OutputName;
use menura_representations::query_tree::{
    Correlation, JoinSides, QueryDimension, QueryDimensionKind, QueryJoin, QueryJoinCondition,
    QueryRelation, RelationJoinKind, ScalarSubquery,
};

use super::block::{Block, query_reference};
use super::{
    Preparer, SUBQUERY_VALUE, VirtualKind, VirtualRelation, nested_block, virtual_relation,
};
use crate::error::BindError;
use crate::names::written_expression_reference;
use crate::walk::for_each_node_mut;

/// `block` with each of its scalar subqueries read through a virtual relation, added to
/// `relations`. A block that had no join gets its unqualified references qualified by the
/// exposed name of its relation, as a block with a join reads them (SQJ-2.4).
///
/// # Errors
///
/// What preparing the block of a subquery reports.
pub(super) fn attach_subqueries(
    preparer: &mut Preparer<'_>,
    block: &mut Block,
    relations: &mut Vec<VirtualRelation>,
) -> Result<(), BindError> {
    if block.subqueries.is_empty() {
        return Ok(());
    }
    if block.joins.is_empty() {
        qualify_references(block)?;
    }
    let subqueries = std::mem::take(&mut block.subqueries);
    let mut aliases = Vec::new();
    for (index, subquery) in subqueries.iter().enumerate() {
        let number = index.saturating_add(1);
        let tree = keyed_tree(subquery)?;
        let inner = preparer.prepared(&tree)?;
        let dataset = preparer.virtual_name();
        let alias = Identifier::delimited(&format!("{}{number}", block.qualifier));
        let Some(alias) = alias else {
            continue;
        };
        let mut relation = virtual_relation(preparer.model, &dataset, &block.relation);
        relation.alias = Some(alias.clone());
        relation.origin = subquery.origin.clone();
        let sides = JoinSides::chain(block.joins.len());
        block
            .joins
            .push(subquery_join(subquery, &alias, relation, sides));
        relations.push(VirtualRelation {
            dataset,
            kind: VirtualKind::Subquery {
                number,
                keys: subquery
                    .correlations
                    .iter()
                    .map(|correlation| written_expression_reference(&correlation.inner))
                    .collect(),
            },
            block: nested_block(inner, true),
            metrics: Vec::new(),
        });
        aliases.push(alias);
    }
    replace_placeholders(block, &aliases)
}

/// The join that reads the virtual relation `relation` of `subquery`, exposed as `alias`, at
/// `sides`: a `LEFT JOIN` on its correlations, or a `CROSS JOIN` when it has none (SQN-4.8).
fn subquery_join(
    subquery: &ScalarSubquery,
    alias: &Identifier,
    relation: QueryRelation,
    sides: JoinSides,
) -> QueryJoin {
    QueryJoin {
        kind: if subquery.correlations.is_empty() {
            RelationJoinKind::Cross
        } else {
            RelationJoinKind::Left
        },
        relation,
        condition: correlation_condition(alias, &subquery.correlations).map(|expression| {
            QueryJoinCondition {
                expression,
                origin: subquery.origin.clone(),
                literal_origins: Vec::new(),
            }
        }),
        using: None,
        sides,
    }
}

/// The tree of the block of `subquery` with its correlation keys as its first columns, named
/// `MENURA_KEY_<n>`, and its one item named [`SUBQUERY_VALUE`] (SQN-4.8).
fn keyed_tree(
    subquery: &ScalarSubquery,
) -> Result<menura_representations::query_tree::QueryTree, BindError> {
    let mut block = Block::of(&subquery.query)?;
    for column in &mut block.columns {
        match column {
            OutputColumn::Dimension(dimension) => {
                dimension.output_name = OutputName::new(SUBQUERY_VALUE);
            }
            OutputColumn::Metric(metric) => metric.output_name = OutputName::new(SUBQUERY_VALUE),
        }
    }
    let keys = subquery
        .correlations
        .iter()
        .enumerate()
        .filter_map(|(index, correlation)| {
            Some(OutputColumn::Dimension(QueryDimension {
                kind: QueryDimensionKind::Field {
                    reference: query_reference(&correlation.inner)?,
                },
                output_name: OutputName::new(&key_name(index.saturating_add(1))),
                origin: subquery.origin.clone(),
            }))
        });
    let mut columns: Vec<_> = keys.collect();
    columns.append(&mut block.columns);
    block.columns = columns;
    Ok(block
        .into_tree()
        .with_nesting(subquery.query.nesting().cloned()))
}

/// The output name of the correlation key `number`, from 1.
fn key_name(number: usize) -> String {
    format!("MENURA_KEY_{number}")
}

/// The `ON` condition that matches the keys of the virtual relation `alias` to the outer sides
/// of `correlations`; `None` without correlation.
fn correlation_condition(alias: &Identifier, correlations: &[Correlation]) -> Option<Expression> {
    correlations
        .iter()
        .enumerate()
        .filter_map(|(index, correlation)| {
            let key = column_reference(alias, &key_name(index.saturating_add(1)))?;
            Some(Expression::Binary {
                operator: BinaryOperator::Equal,
                left: Box::new(key),
                right: Box::new(Expression::Reference(correlation.outer.clone())),
            })
        })
        .reduce(|left, right| Expression::Binary {
            operator: BinaryOperator::And,
            left: Box::new(left),
            right: Box::new(right),
        })
}

/// The reference to the column `name` of the virtual relation `alias`, as its field is named.
fn column_reference(alias: &Identifier, name: &str) -> Option<Expression> {
    Some(Expression::Reference(Reference {
        qualifier: Some(alias.clone()),
        name: Identifier::delimited(&normalize_unquoted_identifier(name))?,
    }))
}

/// `block` with each reference that stands for a scalar subquery replaced by the value
/// column of its virtual relation, `aliases` in subquery order.
fn replace_placeholders(block: &mut Block, aliases: &[Identifier]) -> Result<(), BindError> {
    let qualifier = block.qualifier.clone();
    let numbered = |reference: &Reference| -> Option<usize> {
        let written = reference.qualifier.as_ref()?;
        if !written.is_delimited() || written.text() != qualifier {
            return None;
        }
        reference.name.text().parse().ok()
    };
    block.rewrite(&mut |expression, _, _| {
        for_each_node_mut(expression, &mut |node| {
            let Expression::Reference(reference) = node else {
                return true;
            };
            let value = numbered(reference)
                .and_then(|number| aliases.get(number.checked_sub(1)?))
                .and_then(|alias| column_reference(alias, SUBQUERY_VALUE));
            if let Some(value) = value {
                *node = value;
            }
            false
        });
        Ok(())
    })
}

/// `block`, which has one relation, with each unqualified reference qualified by the exposed
/// name of that relation.
fn qualify_references(block: &mut Block) -> Result<(), BindError> {
    let exposed = block
        .relation
        .alias
        .clone()
        .unwrap_or_else(|| block.relation.dataset.clone());
    let qualify = |reference: &mut Reference| {
        if reference.qualifier.is_none() {
            reference.qualifier = Some(exposed.clone());
        }
    };
    block.rewrite(&mut |expression, _, _| {
        for_each_node_mut(expression, &mut |node| {
            match node {
                Expression::Reference(reference) | Expression::MetricAggregate(reference) => {
                    qualify(reference);
                }
                _ => {}
            }
            true
        });
        Ok(())
    })
}

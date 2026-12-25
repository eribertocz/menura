//! The nested queries of a SQL-form query (SQN-3): each block is prepared for binding as a
//! query tree without nesting.
//!
//! A pass-through relation is substituted into the block that reads it (SQN-3.3). A value
//! query read as a relation, and the block of each scalar subquery, become *virtual
//! relations*: the block that reads one names a dataset that the model does not have, with
//! one field per output column of the value query, which the caller adds to a copy of the
//! model for that block only and replaces by the plan of the value query after E5 (SQN-4.6,
//! SQN-4.8). A scalar subquery is read through a left join, or a cross join when it has no
//! correlation, on its correlation keys (SQN-3.5, SQN-7.2). The `AGG(…)` terms of `HAVING` and
//! `ORDER BY` that no item returns become hidden columns after the visible ones (SQN-4.2,
//! SQN-4.3).

mod block;
mod hidden;
mod measures;
mod raw;
mod scalar;
mod set_operands;
mod substitution;
mod types;
mod virtual_metrics;

pub use raw::reads_ordinary_aggregates;
pub use set_operands::set_operation_types;
pub use types::{
    HavingFilter, NestedBlock, NestedQuery, SetOperationRelation, VirtualKind, VirtualMetric,
    VirtualRelation,
};
pub use virtual_metrics::virtual_metric;

use menura_contracts::types::common::Step;
use menura_model::explanation::{ExplanationEntry, Subject};
use menura_model::expression::Identifier;
use menura_model::internal_model::{InternalModel, NormalizedName};
use menura_representations::columns::OutputColumn;
use menura_representations::logical_plan::SetOperator;
use menura_representations::origin::QueryLocation;
use menura_representations::query_tree::{
    NestedRelation, QueryDimensionKind, QueryRelation, QueryTree, SetOperationQuery,
};
use menura_security::{AdmittedSecurityContext, AuthorizationIndex};

use crate::error::{BindCode, BindDiagnostic, BindError};
use crate::names::written_identifier;
use crate::not_found::not_found;
use crate::resolver::Resolver;
use block::Block;

/// The prefix of the name of every virtual dataset: `$` never starts a dataset name of a
/// model (E0D-1.1), so a virtual dataset never shadows one.
const VIRTUAL_PREFIX: &str = "$menura_relation_";

/// The output name of the value of a scalar subquery in its virtual relation.
pub const SUBQUERY_VALUE: &str = "MENURA_SUBQUERY_VALUE";

/// Prepares `tree`, a SQL-form query, for binding against `model`, whose authorization index
/// is `index`, for the user of `context`: every block becomes a tree without nesting
/// (SQN-3.3, SQN-4.6, SQN-4.8).
///
/// # Errors
///
/// In query order (SQN-3.1): `E_NAME_NOT_FOUND` for a relation of one part that names no CTE
/// (SQN-2.2) or a model relation of a pass-through CTE that is unknown or not authorized
/// (SQN-3.7); `E_METRIC_IN_DIMENSIONS` for a measure column used outside `AGG(…)` and outside a
/// bare item of an unaggregated block, `E_FIELD_IN_METRICS` for `AGG(…)` of a value column of
/// a pass-through relation (SQN-3.2); `EQRY-16` where a measure cannot be carried (SQN-3.4).
pub fn prepare_nested(
    tree: &QueryTree,
    model: &InternalModel,
    index: &AuthorizationIndex,
    context: &AdmittedSecurityContext,
) -> Result<NestedQuery, BindError> {
    let mut preparer = Preparer {
        model,
        resolver: Resolver::new(model, index, context),
        ctes: Vec::new(),
        next: 0,
    };
    let mut ctes = Vec::new();
    for cte in tree.nesting().map_or(&[][..], |nesting| &nesting.ctes) {
        let body = preparer.prepared(&cte.query)?;
        if body.is_pass_through() {
            preparer.check_relations(&body.block)?;
        } else {
            ctes.push(nested_block(body.clone(), true));
        }
        preparer.ctes.push((written_identifier(&cte.name), body));
    }
    let top = preparer.prepared(tree)?;
    check_top_level(&top)?;
    Ok(NestedQuery {
        ctes,
        top: nested_block(top, false),
    })
}

/// A block after its nested relations and scalar subqueries are resolved.
#[derive(Debug, Clone)]
struct Prepared {
    block: Block,
    relations: Vec<VirtualRelation>,
    entries: Vec<ExplanationEntry>,
    /// Whether each column is a measure column (SQN-1.4).
    measures: Vec<bool>,
}

impl Prepared {
    /// Whether the block is a pass-through block (SQN-1.4).
    fn is_pass_through(&self) -> bool {
        self.measures.contains(&true)
    }
}

/// Prepares the blocks of one query.
struct Preparer<'model> {
    model: &'model InternalModel,
    resolver: Resolver<'model>,
    /// The CTEs prepared so far, each with its name as written.
    ctes: Vec<(String, Prepared)>,
    /// The number of virtual datasets named so far.
    next: usize,
}

impl Preparer<'_> {
    /// `tree` with its nested relations resolved: each pass-through relation substituted and
    /// each value query made a virtual relation, then each scalar subquery read through its
    /// virtual relation.
    fn prepared(&mut self, tree: &QueryTree) -> Result<Prepared, BindError> {
        if let Some(rewrite) = raw::rewritten(tree) {
            return self.rewritten(rewrite);
        }
        let mut block = Block::of(tree)?;
        let mut relations = Vec::new();
        let mut entries = Vec::new();
        let slots = std::mem::take(&mut block.slots);
        for (position, slot) in slots.into_iter().enumerate() {
            let Some(nested) = slot else {
                continue;
            };
            let (inner, kind) = self.nested_relation(&block, position, nested)?;
            if kind == VirtualKind::Values {
                check_aggregated_values(&inner)?;
            }
            if inner.is_pass_through() {
                let exposed = substitution::check_carried(&block, position, &inner)?;
                entries.push(substituted_entry(&exposed));
                substitution::substitute(&mut block, inner.clone(), &exposed)?;
                relations.extend(inner.relations);
                entries.extend(inner.entries);
            } else {
                let dataset = self.virtual_name();
                let virtual_block = nested_block(inner, true);
                if let Some(relation) = block.relation_mut(position) {
                    *relation = virtual_relation(self.model, &dataset, relation);
                }
                relations.push(VirtualRelation {
                    dataset,
                    kind,
                    block: virtual_block,
                    metrics: Vec::new(),
                });
            }
        }
        scalar::attach_subqueries(self, &mut block, &mut relations)?;
        let measures = measures::measure_columns(&block, &mut self.resolver);
        Ok(Prepared {
            block,
            relations,
            entries,
            measures,
        })
    }

    /// The prepared block that `rewrite` gives a block with ordinary aggregates, with the
    /// metrics of its value block (SQN-4.5).
    fn rewritten(&mut self, rewrite: raw::RawRewrite) -> Result<Prepared, BindError> {
        let mut prepared = self.prepared(&rewrite.tree)?;
        let values = prepared
            .relations
            .iter_mut()
            .find(|relation| relation.kind == VirtualKind::Values);
        if let Some(values) = values
            && !rewrite.metrics.is_empty()
        {
            values.metrics = rewrite.metrics;
        }
        Ok(prepared)
    }

    /// The prepared query of the nested relation at `position` of `block`, and its kind.
    fn nested_relation(
        &mut self,
        block: &Block,
        position: usize,
        nested: NestedRelation,
    ) -> Result<(Prepared, VirtualKind), BindError> {
        let relation = match position {
            0 => &block.relation,
            _ => match block.joins.get(position - 1) {
                Some(join) => &join.relation,
                None => &block.relation,
            },
        };
        let exposed = written_identifier(relation.alias.as_ref().unwrap_or(&relation.dataset));
        match nested {
            NestedRelation::Cte(index) => {
                let (name, prepared) =
                    self.ctes.get(index).cloned().ok_or_else(|| {
                        not_found(&exposed, "dataset", &relation.origin, Vec::new())
                    })?;
                Ok((prepared, VirtualKind::Cte(name)))
            }
            NestedRelation::Derived(tree) => {
                let kind = match &relation.alias {
                    Some(alias) if raw::is_added(alias, &block.qualifier) => VirtualKind::Values,
                    _ => VirtualKind::Derived(exposed),
                };
                Ok((self.prepared(&tree)?, kind))
            }
            NestedRelation::SetOperation(operation) => self.set_operation(&operation),
            NestedRelation::Unknown(name) => Err(not_found(
                &written_identifier(&name),
                "dataset",
                &relation.origin,
                Vec::new(),
            )),
        }
    }

    /// The prepared left operand of `operation` and the kind of its virtual relation, which
    /// holds its right operand.
    ///
    /// # Errors
    ///
    /// The errors of each operand, in text order; `EQRY-16` for an operand with a measure
    /// column (SQN-3.4, SQN-5.3).
    fn set_operation(
        &mut self,
        operation: &SetOperationQuery,
    ) -> Result<(Prepared, VirtualKind), BindError> {
        let left = self.prepared(&operation.left)?;
        check_operand(&left, operation.operator)?;
        let right = self.prepared(&operation.right)?;
        check_operand(&right, operation.operator)?;
        let kind = VirtualKind::SetOperation(Box::new(SetOperationRelation {
            operator: operation.operator,
            all: operation.all,
            right: nested_block(right, true),
            origin: operation.origin.clone(),
        }));
        Ok((left, kind))
    }

    /// A name for a new virtual dataset.
    fn virtual_name(&mut self) -> NormalizedName {
        self.next += 1;
        NormalizedName::new(&format!("{VIRTUAL_PREFIX}{}", self.next))
    }

    /// `E_NAME_NOT_FOUND` for the first model relation of `block` that is unknown or not
    /// authorized (SQN-3.7).
    fn check_relations(&mut self, block: &Block) -> Result<(), BindError> {
        let relations =
            std::iter::once(&block.relation).chain(block.joins.iter().map(|join| &join.relation));
        for relation in relations {
            let is_virtual = relation.dataset.text().starts_with(VIRTUAL_PREFIX);
            if !is_virtual && self.resolver.relation(relation).is_none() {
                let written = format!(
                    "{}.{}",
                    written_identifier(&relation.model),
                    written_identifier(&relation.dataset)
                );
                return Err(not_found(&written, "dataset", &relation.origin, Vec::new()));
            }
        }
        Ok(())
    }
}

/// The block to bind of `prepared`, a nested query when `nested`.
fn nested_block(prepared: Prepared, nested: bool) -> NestedBlock {
    hidden::finished(prepared.block, prepared.relations, prepared.entries, nested)
}

/// The relation that reads the virtual dataset `dataset` in place of `relation`, under the
/// same exposed name.
fn virtual_relation(
    model: &InternalModel,
    dataset: &NormalizedName,
    relation: &QueryRelation,
) -> QueryRelation {
    let model_name = Identifier::delimited(model.parts().name.as_str());
    let dataset_name = Identifier::delimited(dataset.as_str());
    QueryRelation {
        model: model_name.unwrap_or_else(|| relation.model.clone()),
        dataset: dataset_name.unwrap_or_else(|| relation.dataset.clone()),
        alias: Some(
            relation
                .alias
                .clone()
                .unwrap_or_else(|| relation.dataset.clone()),
        ),
        origin: relation.origin.clone(),
    }
}

/// The `SQN-3.3` entry of the pass-through relation whose exposed name is `exposed`.
fn substituted_entry(exposed: &str) -> ExplanationEntry {
    ExplanationEntry {
        code: "SQN-3.3",
        step: Step::E2,
        subject: Subject::Relation(exposed.to_owned()),
        decision: "substituted".to_owned(),
        reason: "a pass-through relation is compiled as the FROM clause and WHERE predicate of \
                 its block, which changes no result"
            .to_owned(),
    }
}

/// `EQRY-16` for a measure column in the result of the top-level query (SQN-3.4).
fn check_top_level(top: &Prepared) -> Result<(), BindError> {
    match first_measure(top) {
        Some((name, origin)) => Err(measure_not_carried(
            &format!("the measure column `{name}` in the result of the top-level query"),
            origin,
        )),
        None => Ok(()),
    }
}

/// `E_METRIC_IN_DIMENSIONS` for a metric or measure column that an ordinary aggregate reads:
/// the first measure column of `values`, the block of its arguments (SQN-4.1, E2-5 row 4).
fn check_aggregated_values(values: &Prepared) -> Result<(), BindError> {
    let position = values.measures.iter().position(|measure| *measure);
    let column = position.and_then(|position| values.block.columns.get(position));
    let Some(OutputColumn::Dimension(dimension)) = column else {
        return Ok(());
    };
    let written = match &dimension.kind {
        QueryDimensionKind::Field { reference } => crate::names::written_reference(reference),
        QueryDimensionKind::Expression(_) => String::new(),
    };
    Err(BindDiagnostic::new(
        BindCode::MetricInDimensions,
        format!(
            "`{written}` is a metric or a measure column inside an ordinary aggregate; \
             aggregate it with AGG(…)"
        ),
        &dimension.origin,
    )
    .into())
}

/// `EQRY-16` for a measure column of `operand`, an operand of `operator` (SQN-3.4, SQN-5.3).
fn check_operand(operand: &Prepared, operator: SetOperator) -> Result<(), BindError> {
    match first_measure(operand) {
        Some((name, origin)) => Err(measure_not_carried(
            &format!(
                "the measure column `{name}` of an operand of {}",
                operator.keyword()
            ),
            origin,
        )),
        None => Ok(()),
    }
}

/// The output name and the location of the first measure column of `prepared`.
fn first_measure(prepared: &Prepared) -> Option<(&str, &QueryLocation)> {
    let position = prepared.measures.iter().position(|measure| *measure)?;
    Some(match prepared.block.columns.get(position) {
        Some(OutputColumn::Dimension(dimension)) => {
            (dimension.output_name.as_str(), &dimension.origin)
        }
        Some(OutputColumn::Metric(metric)) => (metric.output_name.as_str(), &metric.origin),
        None => ("", &prepared.block.relation.origin),
    })
}

/// `EQRY-16` for `construct`, which cannot carry a measure (SQN-3.4).
fn measure_not_carried(construct: &str, origin: &QueryLocation) -> BindError {
    BindDiagnostic::new(
        BindCode::MeasureNotCarried,
        format!(
            "{construct} cannot carry a measure: aggregate it with AGG(…) in the block that \
             reads it"
        ),
        origin,
    )
    .into()
}

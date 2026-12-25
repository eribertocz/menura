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
mod scalar;
mod substitution;

use menura_contracts::normalize_unquoted_identifier;
use menura_contracts::types::common::Step;
use menura_model::explanation::{ExplanationEntry, Subject};
use menura_model::expression::{Expression, Identifier};
use menura_model::internal_model::{InternalModel, NormalizedName};
use menura_representations::columns::OutputColumn;
use menura_representations::origin::QueryLocation;
use menura_representations::query_tree::{NestedRelation, QueryLimit, QueryRelation, QueryTree};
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

/// A block ready to bind.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NestedBlock {
    /// Its tree, without nesting: its visible columns, then its hidden ones.
    pub tree: QueryTree,
    /// The number of its visible columns.
    pub visible: usize,
    /// Its `HAVING` condition, over the output names of the tree (SQN-4.3).
    pub having: Option<HavingFilter>,
    /// The `LIMIT` of a nested query, which E4 applies after the order the tree states, with
    /// the tie-breakers of SQN-4.7; the tree itself has no `LIMIT` then (SQN-2.7).
    pub nested_limit: Option<QueryLimit>,
    /// Whether the block is unaggregated: one row per row of its `FROM` (SQN-4.4).
    pub unaggregated: bool,
    /// The virtual relations it reads, in query order.
    pub relations: Vec<VirtualRelation>,
    /// Its `SQN-3.3` explanation entries, in query order.
    pub entries: Vec<ExplanationEntry>,
}

/// The `HAVING` condition of a block, whose references name output columns of its tree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HavingFilter {
    /// The condition.
    pub predicate: Expression,
    /// Where `HAVING` is written.
    pub origin: QueryLocation,
}

/// A value query or a scalar subquery that a block reads as a dataset of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VirtualRelation {
    /// The name of the virtual dataset.
    pub dataset: NormalizedName,
    /// What the relation is.
    pub kind: VirtualKind,
    /// Its block.
    pub block: NestedBlock,
}

impl VirtualRelation {
    /// The name of each field of the virtual dataset, in output order: the upper-case mapping
    /// of the output name of each visible column of its block (E0D-1.1).
    #[must_use]
    pub fn field_names(&self) -> Vec<NormalizedName> {
        self.block
            .tree
            .columns()
            .iter()
            .take(self.block.visible)
            .map(|column| {
                let name = match column {
                    OutputColumn::Dimension(dimension) => &dimension.output_name,
                    OutputColumn::Metric(metric) => &metric.output_name,
                };
                NormalizedName::new(&normalize_unquoted_identifier(name.as_str()))
            })
            .collect()
    }
}

/// What a virtual relation is, which names the subjects inside it (SQN-7.4).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VirtualKind {
    /// A reference to a value CTE, with the CTE name as written.
    Cte(String),
    /// A derived table, with its alias as written.
    Derived(String),
    /// A scalar subquery, numbered from 1 in text order in its block, with its correlation
    /// keys as written (SQN-3.5).
    Subquery {
        /// Its number.
        number: usize,
        /// Its correlation keys.
        keys: Vec<String>,
    },
}

impl VirtualKind {
    /// The prefix of the subjects inside the relation (SQN-7.4).
    #[must_use]
    pub fn path(&self) -> String {
        match self {
            Self::Cte(name) => format!("cte:{name}/"),
            Self::Derived(alias) => format!("derived:{alias}/"),
            Self::Subquery { number, .. } => format!("subquery:{number}/"),
        }
    }
}

/// A SQL-form query with nested queries, prepared for binding.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NestedQuery {
    /// The block of each value CTE, in text order, bound once for its errors and its
    /// authorization whether or not a query reads it (SQN-3.1, SQN-3.7).
    pub ctes: Vec<NestedBlock>,
    /// The top-level query.
    pub top: NestedBlock,
}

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
/// a pass-through relation (SQN-3.2); `EQRY-16` where a measure cannot be carried (SQN-3.4);
/// then `EQRY-05` for a top-level query without aggregation (SQN-1.3).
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
        let mut block = Block::of(tree)?;
        let mut relations = Vec::new();
        let mut entries = Vec::new();
        let slots = std::mem::take(&mut block.slots);
        for (position, slot) in slots.into_iter().enumerate() {
            let Some(nested) = slot else {
                continue;
            };
            let (inner, kind) = self.nested_relation(&block, position, nested)?;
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
                Ok((self.prepared(&tree)?, VirtualKind::Derived(exposed)))
            }
            NestedRelation::Unknown(name) => Err(not_found(
                &written_identifier(&name),
                "dataset",
                &relation.origin,
                Vec::new(),
            )),
        }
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

/// `EQRY-16` for a measure column in the result of the top-level query (SQN-3.4), then
/// `EQRY-05` for a top-level query without aggregation (SQN-1.3).
fn check_top_level(top: &Prepared) -> Result<(), BindError> {
    if let Some(position) = top.measures.iter().position(|measure| *measure) {
        let (name, origin) = match top.block.columns.get(position) {
            Some(OutputColumn::Dimension(dimension)) => {
                (dimension.output_name.as_str(), &dimension.origin)
            }
            Some(OutputColumn::Metric(metric)) => (metric.output_name.as_str(), &metric.origin),
            None => ("", &top.block.relation.origin),
        };
        return Err(measure_not_carried(
            &format!("the measure column `{name}` in the result of the top-level query"),
            origin,
        ));
    }
    if hidden::is_unaggregated(&top.block) {
        return Err(BindDiagnostic::new(
            BindCode::OutsideSubset,
            "a query with no AGG(…) item is outside the SQL subset of version 1".to_owned(),
            &top.block.relation.origin,
        )
        .into());
    }
    Ok(())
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

//! The visible rows V(D) of a dataset over its `Scan` (E4-6.1, E4-6.5, E4-6.5a, E4-6.5b,
//! E4-6.5c): a `RowPolicy` for its own applicable policies (E4-3.17), directly over the `Scan`, then one
//! `SemiJoin` per relationship E4-6.5 follows, by relationship name. Each `SemiJoin` holds the
//! unfiltered `Scan` of the related dataset D' and the plan of V(D'), built the same way with
//! D' added to the current chain, so cycles are cut where they come back. The plan of V(D') is
//! built once per plan for each pair (D', A), A the datasets of the chain that D' reaches, and
//! shared by every `SemiJoin` that reads it (E4-6.5c, R13).

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Arc;

use menura_contracts::types::catalog::CatalogSchemaDocument;
use menura_model::expression::Expression;
use menura_model::internal_model::{
    Dataset, GraphEdge, InternalModel, NormalizedName, Relationship,
};
use menura_representations::logical_plan::{
    JoinCondition, Operation, PlanNode, RowPolicyOperation, SemiJoinOperation,
};
use menura_representations::names::{ColumnName, ColumnPrefix};
use menura_representations::origin::Origin;

use crate::columns::{column_reference, over_scan, read_fields};
use crate::coverage::{PlacedCoverage, placed_coverage};
use crate::error::{InvariantViolation, PlanError};
use crate::followed::PolicyGraph;
use crate::joins::coverage;
use crate::layout::key_name;
use crate::policy_visits::{RowFilter, RowFilters};
use crate::rewrite::rewrite;
use crate::scan::scan;

/// What the visible rows of every dataset are built from.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Visibility<'plan> {
    /// The model.
    pub(crate) model: &'plan InternalModel,
    /// The usable graph, indexed.
    pub(crate) graph: &'plan PolicyGraph<'plan>,
    /// The row filters of the user, by dataset.
    pub(crate) filters: &'plan RowFilters,
    /// The admitted catalog schema.
    pub(crate) catalog: &'plan CatalogSchemaDocument,
    /// The visible rows already planned in this plan.
    pub(crate) shared: &'plan SharedVisibleRows,
}

/// The pair (D, A) of E4-6.5c: a dataset and the datasets of the current chain it reaches,
/// ordered by name.
type SharedKey = (NormalizedName, Vec<NormalizedName>);

/// The plans of visible rows built so far in one plan, by pair (D, A), each shared by every
/// `SemiJoin` that reads it (E4-6.5c). One per plan: the branches, context queries and
/// populations of a query read the same ones.
#[derive(Debug, Default)]
pub(crate) struct SharedVisibleRows(RefCell<BTreeMap<SharedKey, Arc<PlanNode>>>);

impl SharedVisibleRows {
    fn get(&self, key: &SharedKey) -> Option<Arc<PlanNode>> {
        self.0.borrow().get(key).cloned()
    }

    fn insert(&self, key: SharedKey, node: Arc<PlanNode>) {
        self.0.borrow_mut().insert(key, node);
    }
}

impl Visibility<'_> {
    /// The fields of `dataset` its visible rows read over its own `Scan`: those of its own row
    /// filter, then the [`key_name`] of the `from_columns` of every relationship it follows.
    ///
    /// # Errors
    ///
    /// An internal error for a relationship the model does not have or an empty name.
    pub(crate) fn fields(&self, dataset: &Dataset) -> Result<Vec<NormalizedName>, PlanError> {
        self.fields_on_chain(dataset, std::slice::from_ref(&dataset.name))
    }

    /// The `Scan` columns of the fields that the visible rows of `dataset`, the dataset of a
    /// join instance whose columns are under `prefix`, read.
    ///
    /// # Errors
    ///
    /// As [`Self::fields`].
    pub(crate) fn instance_fields(
        &self,
        dataset: &Dataset,
        prefix: &ColumnPrefix,
    ) -> Result<Vec<NormalizedName>, PlanError> {
        Ok(self
            .fields(dataset)?
            .iter()
            .map(|field| NormalizedName::new(prefix.column(field.as_str()).as_str()))
            .collect())
    }

    /// The visible rows of `dataset` over its `scan`, whose columns are the fields of
    /// `dataset` under `prefix` (none for the home dataset).
    ///
    /// # Errors
    ///
    /// An internal error for a relationship or dataset the model does not have, a related
    /// dataset E0 marks unusable, or an empty name.
    pub(crate) fn visible_rows(
        &self,
        scan: PlanNode,
        dataset: &Dataset,
        prefix: Option<&ColumnPrefix>,
    ) -> Result<PlanNode, PlanError> {
        self.visible_on_chain(scan, dataset, prefix, std::slice::from_ref(&dataset.name))
    }

    fn fields_on_chain(
        &self,
        dataset: &Dataset,
        chain: &[NormalizedName],
    ) -> Result<Vec<NormalizedName>, PlanError> {
        let mut fields = Vec::new();
        if let Some(own) = self.own_filter(dataset)? {
            let predicate = over_scan(&own.filter, None).map_err(|violation| {
                PlanError::invariant(violation, &Origin::Model(own.location.clone()))
            })?;
            read_fields(&predicate, &mut fields);
        }
        for edge in self.graph.followed(&dataset.name, chain) {
            let relationship = self
                .model
                .relationship(&edge.relationship)
                .ok_or_else(|| unknown_relationship(dataset))?
                .leaving(&edge.from);
            fields.extend(
                relationship
                    .from_columns
                    .iter()
                    .map(|key| key_name(dataset, key)),
            );
            if let Some(range) = self.model.temporal_range(&relationship) {
                fields.push(range.from_time.clone());
            }
        }
        Ok(fields)
    }

    fn visible_on_chain(
        &self,
        scanned: PlanNode,
        dataset: &Dataset,
        prefix: Option<&ColumnPrefix>,
        chain: &[NormalizedName],
    ) -> Result<PlanNode, PlanError> {
        let mut node = scanned;
        if let Some(own) = self.own_filter(dataset)? {
            let origin = Origin::Model(own.location.clone());
            let predicate = over_scan(&own.filter, None)
                .and_then(|predicate| prefixed(&predicate, prefix))
                .map_err(|violation| PlanError::invariant(violation, &origin))?;
            let schema = node.schema().clone();
            node = PlanNode::new(
                Operation::RowPolicy(RowPolicyOperation::new(
                    node,
                    dataset.name.clone(),
                    own.names.clone(),
                    predicate,
                )),
                schema,
                origin,
            );
        }
        for edge in self.graph.followed(&dataset.name, chain) {
            node = self.semi_join(node, dataset, edge, prefix, chain)?;
        }
        Ok(node)
    }

    /// The row filter of `dataset`; `None` when it has no policy. A dataset with policies
    /// whose filter was not computed is an internal error, never a dataset without filter.
    fn own_filter(&self, dataset: &Dataset) -> Result<Option<&RowFilter>, PlanError> {
        match self.filters.of(&dataset.name) {
            Some(own) => Ok(Some(own)),
            None if dataset.row_policies.is_empty() => Ok(None),
            None => Err(PlanError::invariant(
                InvariantViolation::UnvisitedPolicies,
                &Origin::Model(dataset.location.clone()),
            )),
        }
    }

    /// The dataset `edge` reaches, which E0 must not mark unusable.
    fn related_dataset(&self, edge: &GraphEdge, origin: &Origin) -> Result<&Dataset, PlanError> {
        let related = self
            .model
            .dataset(&edge.to)
            .ok_or_else(|| PlanError::invariant(InvariantViolation::UnknownDataset, origin))?;
        if related.query_errors.is_empty() {
            Ok(related)
        } else {
            Err(PlanError::invariant(
                InvariantViolation::UnusableDataset,
                &Origin::Model(related.location.clone()),
            ))
        }
    }

    /// The coverage condition of a `SemiJoin` along `relationship` when it is temporal
    /// (VAL-2.17): `from_time` under `prefix`, the range over the unprefixed `Scan` of the
    /// related dataset.
    fn placed(
        &self,
        relationship: &Relationship,
        prefix: Option<&ColumnPrefix>,
        origin: &Origin,
    ) -> Result<Option<PlacedCoverage>, PlanError> {
        placed_coverage(
            relationship,
            self.model,
            |field| Ok(column_of(field, prefix)),
            |field| Ok(ColumnName::new(field.as_str())),
        )
        .map_err(|violation| PlanError::invariant(violation, origin))
    }

    /// The plan of the visible rows of `dataset`, the last dataset of `chain`, that every
    /// `SemiJoin` reading them shares (E4-6.5c): built at its first reader for its pair (D, A),
    /// over a `Scan` of the columns that every relationship arriving at `dataset` compares
    /// (see [`Self::arriving_fields`]) and those its own visibility reads.
    ///
    /// # Errors
    ///
    /// As [`Self::visible_rows`].
    fn shared_visible(
        &self,
        dataset: &Dataset,
        chain: &[NormalizedName],
    ) -> Result<Arc<PlanNode>, PlanError> {
        let key = (
            dataset.name.clone(),
            self.graph.reached_on_chain(&dataset.name, chain),
        );
        if let Some(found) = self.shared.get(&key) {
            return Ok(found);
        }
        let mut fields = self.arriving_fields(dataset)?;
        fields.extend(self.fields_on_chain(dataset, chain)?);
        let scanned = scan(dataset, &fields, self.catalog, None)?;
        let node = Arc::new(self.visible_on_chain(scanned, dataset, None, chain)?);
        self.shared.insert(key, Arc::clone(&node));
        Ok(node)
    }

    /// The columns a `SemiJoin` along any usable relationship arriving at `dataset` compares
    /// with its visible rows: for each such relationship, by name, the [`key_name`] of its
    /// `to_columns`, then the range of its coverage when it is temporal. So the shared plan of
    /// V(D) serves every reader, whichever reaches it first.
    ///
    /// # Errors
    ///
    /// An internal error for a relationship the model does not have.
    fn arriving_fields(&self, dataset: &Dataset) -> Result<Vec<NormalizedName>, PlanError> {
        let mut fields = Vec::new();
        for edge in self.graph.arriving(&dataset.name) {
            let relationship = self
                .model
                .relationship(&edge.relationship)
                .ok_or_else(|| unknown_relationship(dataset))?
                .leaving(&edge.from);
            let relationship = relationship.as_ref();
            let origin = Origin::Model(relationship.location.clone());
            let placed = self.placed(relationship, None, &origin)?;
            fields.extend(related_fields(relationship, dataset, placed.as_ref()));
        }
        Ok(fields)
    }

    /// The `SemiJoin` of `input`, rows of `dataset`, along `edge`.
    fn semi_join(
        &self,
        input: PlanNode,
        dataset: &Dataset,
        edge: &GraphEdge,
        prefix: Option<&ColumnPrefix>,
        chain: &[NormalizedName],
    ) -> Result<PlanNode, PlanError> {
        let relationship = self
            .model
            .relationship(&edge.relationship)
            .ok_or_else(|| unknown_relationship(dataset))?
            .leaving(&edge.from);
        let relationship = relationship.as_ref();
        let origin = Origin::Model(relationship.location.clone());
        let related = self.related_dataset(edge, &origin)?;
        let on = key_pairs(relationship, dataset, related, prefix);
        let placed = self.placed(relationship, prefix, &origin)?;
        let related_chain = self
            .graph
            .stepped_chain(chain, &dataset.name, &related.name);
        let all_fields = related_fields(relationship, related, placed.as_ref());
        let related_all = scan(related, &all_fields, self.catalog, None)?;
        let related_visible = self.shared_visible(related, &related_chain)?;
        let temporal = placed
            .map(|placed| coverage(&placed, input.schema(), related_all.schema()))
            .transpose()
            .map_err(|violation| PlanError::invariant(violation, &origin))?;
        let schema = input.schema().clone();
        Ok(PlanNode::new(
            Operation::SemiJoin(SemiJoinOperation::new(
                input,
                relationship.name.clone(),
                on,
                temporal,
                related_all,
                related_visible,
            )),
            schema,
            origin,
        ))
    }
}

/// The columns the `Scan`s of `related`, the related dataset of a `SemiJoin` along
/// `relationship`, read: the [`key_name`] of each of its `to_columns`, then the range of
/// `placed` when it is temporal.
fn related_fields(
    relationship: &Relationship,
    related: &Dataset,
    placed: Option<&PlacedCoverage>,
) -> Vec<NormalizedName> {
    let mut fields: Vec<NormalizedName> = relationship
        .to_columns
        .iter()
        .map(|key| key_name(related, key))
        .collect();
    if let Some(placed) = placed {
        for column in [&placed.valid_from, &placed.valid_to] {
            fields.push(NormalizedName::new(column.as_str()));
        }
    }
    fields
}

/// The equalities of `relationship` from `dataset` to `related`: the [`key_name`] of each
/// `from_columns` key of `dataset` as a column of the input under `prefix`, with the
/// [`key_name`] of its paired `to_columns` key of `related`. A key that is a source column and
/// not a field is read under the source prefix of its dataset (E0D-3.1).
fn key_pairs(
    relationship: &Relationship,
    dataset: &Dataset,
    related: &Dataset,
    prefix: Option<&ColumnPrefix>,
) -> Vec<JoinCondition> {
    relationship
        .from_columns
        .iter()
        .zip(&relationship.to_columns)
        .map(|(from, to)| JoinCondition {
            left: column_of(&key_name(dataset, from), prefix),
            right: ColumnName::new(key_name(related, to).as_str()),
        })
        .collect()
}

fn unknown_relationship(dataset: &Dataset) -> PlanError {
    PlanError::invariant(
        InvariantViolation::UnknownRelationship,
        &Origin::Model(dataset.location.clone()),
    )
}

/// The `Scan` column of `field` under `prefix`.
fn column_of(field: &NormalizedName, prefix: Option<&ColumnPrefix>) -> ColumnName {
    prefix.map_or_else(
        || ColumnName::new(field.as_str()),
        |prefix| prefix.column(field.as_str()),
    )
}

/// `predicate`, over the unprefixed `Scan` columns, with every column under `prefix`.
fn prefixed(
    predicate: &Expression,
    prefix: Option<&ColumnPrefix>,
) -> Result<Expression, InvariantViolation> {
    let Some(prefix) = prefix else {
        return Ok(predicate.clone());
    };
    rewrite(predicate, &mut |node| match node {
        Expression::Reference(reference) => column_reference(
            column_of(&NormalizedName::new(reference.name.text()), Some(prefix)).as_str(),
        )
        .map(Some),
        _ => Ok(None),
    })
}

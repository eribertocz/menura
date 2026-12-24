//! The visible rows V(D) of a dataset over its `Scan` (E4-6.1, E4-6.5, E4-6.5a, E4-6.5b,
//! E4-6.5c): a `RowPolicy` for its own applicable policies (E4-3.17), directly over the `Scan`, then one
//! `SemiJoin` per relationship E4-6.5 follows, by relationship name. Each `SemiJoin` holds the
//! unfiltered `Scan` of the related dataset D' and the plan of V(D'), built the same way with
//! D' added to the current chain, so cycles are cut where they come back. The plan of V(D') is
//! built once per plan for each pair (D', A), A the datasets of the chain that D' reaches, and
//! shared by every `SemiJoin` that reads it (E4-6.5c, R13). The plans are built with an
//! explicit stack, never by recursion, so the depth of a plan cannot exhaust the thread stack.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::sync::Arc;

use menura_contracts::types::catalog::CatalogSchemaDocument;
use menura_model::internal_model::{
    Dataset, GraphEdge, InternalModel, NormalizedName, Relationship,
};
use menura_representations::logical_plan::{Operation, PlanNode, RowPolicyOperation};
use menura_representations::names::{ColumnName, ColumnPrefix};
use menura_representations::origin::Origin;

use crate::columns::{over_scan, read_fields};
use crate::coverage::{PlacedCoverage, placed_coverage};
use crate::error::{InvariantViolation, PlanError};
use crate::followed::PolicyGraph;
use crate::layout::key_name;
use crate::policy_visits::{RowFilter, RowFilters};
use crate::scan::scan;
use crate::visible_parts::{
    Building, PendingSemiJoin, SharedKey, column_of, key_pairs, prefixed, related_fields,
    unknown_relationship,
};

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

impl<'plan> Visibility<'plan> {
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
        self.visible_on_chain(scan, dataset, prefix, vec![dataset.name.clone()])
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

    /// The visible rows of `dataset`, the last dataset of `chain`, over `scanned`, whose
    /// columns are under `prefix`. The plans of the visible rows that its `SemiJoin`s read are
    /// built with an explicit stack of the datasets whose visible rows are being built, not
    /// by recursion, so the depth of the plan never exhausts the thread stack (R13).
    fn visible_on_chain<'walk>(
        &self,
        scanned: PlanNode,
        dataset: &'walk Dataset,
        prefix: Option<&'walk ColumnPrefix>,
        chain: Vec<NormalizedName>,
    ) -> Result<PlanNode, PlanError>
    where
        'plan: 'walk,
    {
        let mut current = self.building(scanned, dataset, prefix, chain)?;
        let mut waiting: Vec<(Building<'walk>, PendingSemiJoin<'plan>)> = Vec::new();
        loop {
            if let Some(edge) = current.edges.next() {
                let pending = self.pending_semi_join(&current, edge)?;
                if let Some(found) = self.shared.get(&pending.key) {
                    current.node = pending.semi_join(current.node, found)?;
                } else {
                    let next = self.shared_building(&pending)?;
                    waiting.push((current, pending));
                    current = next;
                }
                continue;
            }
            let Some((mut reader, pending)) = waiting.pop() else {
                return Ok(current.node);
            };
            let node = Arc::new(current.node);
            self.shared.insert(pending.key.clone(), Arc::clone(&node));
            reader.node = pending.semi_join(reader.node, node)?;
            current = reader;
        }
    }

    /// The start of the visible rows of `dataset` over `scanned`: its own `RowPolicy`, with
    /// the relationships it follows still to join.
    fn building<'walk>(
        &self,
        scanned: PlanNode,
        dataset: &'walk Dataset,
        prefix: Option<&'walk ColumnPrefix>,
        chain: Vec<NormalizedName>,
    ) -> Result<Building<'walk>, PlanError>
    where
        'plan: 'walk,
    {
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
        let edges = self.graph.followed(&dataset.name, &chain).into_iter();
        Ok(Building {
            dataset,
            prefix,
            chain,
            node,
            edges,
        })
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
    fn related_dataset(
        &self,
        edge: &GraphEdge,
        origin: &Origin,
    ) -> Result<&'plan Dataset, PlanError> {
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

    /// The start of the plan of the visible rows that `pending` reads, shared by every
    /// `SemiJoin` reading them (E4-6.5c): built at its first reader for its pair (D, A), over
    /// a `Scan` of the columns that every relationship arriving at its dataset compares (see
    /// [`Self::arriving_fields`]) and those its own visibility reads.
    ///
    /// # Errors
    ///
    /// As [`Self::visible_rows`].
    fn shared_building(
        &self,
        pending: &PendingSemiJoin<'plan>,
    ) -> Result<Building<'plan>, PlanError> {
        let related = pending.related;
        let mut fields = self.arriving_fields(related)?;
        fields.extend(self.fields_on_chain(related, &pending.related_chain)?);
        let scanned = scan(related, &fields, self.catalog, None)?;
        self.building(scanned, related, None, pending.related_chain.clone())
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

    /// What the `SemiJoin` of the visible rows that `building` builds along `edge` needs
    /// before the visible rows of the related dataset: the relationship, the related dataset
    /// and its chain, the key pairs, the temporal coverage, the unfiltered `Scan` and the pair
    /// (D, A) of the visible rows it reads.
    fn pending_semi_join(
        &self,
        building: &Building<'_>,
        edge: &GraphEdge,
    ) -> Result<PendingSemiJoin<'plan>, PlanError> {
        let dataset = building.dataset;
        let relationship = self
            .model
            .relationship(&edge.relationship)
            .ok_or_else(|| unknown_relationship(dataset))?
            .leaving(&edge.from);
        let origin = Origin::Model(relationship.location.clone());
        let related = self.related_dataset(edge, &origin)?;
        let on = key_pairs(&relationship, dataset, related, building.prefix);
        let placed = self.placed(&relationship, building.prefix, &origin)?;
        let related_chain = self
            .graph
            .stepped_chain(&building.chain, &dataset.name, &related.name);
        let all_fields = related_fields(&relationship, related, placed.as_ref());
        let related_all = scan(related, &all_fields, self.catalog, None)?;
        let key = (
            related.name.clone(),
            self.graph.reached_on_chain(&related.name, &related_chain),
        );
        Ok(PendingSemiJoin {
            relationship: relationship.name.clone(),
            origin,
            related,
            related_chain,
            on,
            placed,
            related_all,
            key,
        })
    }
}

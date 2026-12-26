//! Where every field of a branch is read: the home `Scan` or the `Scan` of a join instance,
//! and the name of its plan column (E3-4.2a, E6-4.12).

use std::collections::{BTreeMap, BTreeSet};

use menura_model::internal_model::{
    Dataset, FieldPath, InternalModel, NormalizedName, Relationship,
};
use menura_representations::logical_plan::JoinCondition;
use menura_representations::names::{ColumnName, ColumnPrefix};
use menura_representations::non_empty::NonEmpty;
use menura_representations::origin::Origin;
use menura_representations::paths::{Branch, InstanceId, JoinInstance, QueryElement};

use crate::columns::source_prefix;
use crate::coverage::{PlacedCoverage, placed_coverage};
use crate::error::{InvariantViolation, PlanError};

/// The name of the synthesized row identity before it is made unique (E4-4.0f).
const IDENTITY: &str = "menura.row_identity";

/// One join instance of the branch, with the dataset it reads and the prefix of its columns.
pub(crate) struct PlacedInstance<'model> {
    /// The dataset the instance reaches.
    pub(crate) dataset: &'model Dataset,
    /// The origin of its `Join`: the relationship it crosses.
    pub(crate) origin: Origin,
    /// The relationship it crosses.
    pub(crate) relationship: NormalizedName,
    /// The prefix of the columns of its `Scan` (E6-4.12).
    pub(crate) prefix: ColumnPrefix,
    /// The equalities of its `Join`, over the plan columns.
    pub(crate) on: NonEmpty<JoinCondition>,
    /// Along a temporal relationship, the coverage its `Join` also requires, over the plan
    /// columns (VAL-2.8): `from_time` read from the instance the step starts from (E3-4.2a),
    /// the range read from this instance. `None` for a plain relationship.
    pub(crate) temporal: Option<PlacedCoverage>,
}

/// The datasets and column names of one branch.
pub(crate) struct Layout<'model> {
    home: &'model Dataset,
    branch: &'model Branch,
    instances: Vec<PlacedInstance<'model>>,
    identity: ColumnName,
    /// The columns of the home `Scan` and of the `Scan` of every instance, and the identity.
    taken: BTreeSet<String>,
}

impl<'model> Layout<'model> {
    /// The layout of `branch`, whose home dataset is `home`, over `model`.
    ///
    /// # Errors
    ///
    /// An internal error for an instance whose dataset or relationship the model does not
    /// have or does not match its step, whose dataset has row policies, which need
    /// visibility on every `Scan` (E4-6.5c), or whose relationship columns are neither fields
    /// nor source columns of its datasets (E0D-3.1).
    pub(crate) fn new(
        branch: &'model Branch,
        home: &'model Dataset,
        model: &'model InternalModel,
        keys: &RelationshipKeys,
    ) -> Result<Self, PlanError> {
        let mut layout = Self {
            home,
            branch,
            instances: Vec::new(),
            identity: ColumnName::new(IDENTITY),
            taken: BTreeSet::new(),
        };
        let mut taken: BTreeSet<String> = home
            .fields
            .iter()
            .map(|field| field.name.as_str().to_owned())
            .collect();
        for instance in branch.join_tree.instances() {
            let placed = layout.place(instance, model, keys, &mut taken)?;
            layout.instances.push(placed);
        }
        let mut identity = String::from(IDENTITY);
        while taken.contains(&identity) {
            identity.push('.');
        }
        layout.identity = ColumnName::new(&identity);
        taken.insert(identity);
        layout.taken = taken;
        Ok(layout)
    }

    /// The name of a column that the plan synthesizes from `base`, which starts with the
    /// `menura.` prefix: `base` followed by as many `.` as make it differ from every column of
    /// the branch (E6-4.12). A source column never collides with it: its prefix is
    /// `menura.source.`.
    pub(crate) fn synthesized(&self, base: &str) -> ColumnName {
        let mut name = String::from(base);
        while self.taken.contains(&name) {
            name.push('.');
        }
        ColumnName::new(&name)
    }

    /// The instance `instance`, placed after the instances before it, with a prefix none of
    /// whose columns is already `taken`; its columns are then taken.
    fn place(
        &self,
        instance: &JoinInstance,
        model: &'model InternalModel,
        keys: &RelationshipKeys,
        taken: &mut BTreeSet<String>,
    ) -> Result<PlacedInstance<'model>, PlanError> {
        let step = &instance.step;
        let home_origin = Origin::Model(self.home.location.clone());
        let relationship = model
            .relationship(&step.relationship)
            .ok_or_else(|| {
                PlanError::invariant(InvariantViolation::UnknownRelationship, &home_origin)
            })?
            .leaving(&step.from);
        let relationship = relationship.as_ref();
        let origin = Origin::Model(relationship.location.clone());
        let fail = |violation| PlanError::invariant(violation, &origin);
        let dataset = model
            .dataset(&step.to)
            .ok_or_else(|| fail(InvariantViolation::UnknownDataset))?;
        let parent_dataset = self.dataset(instance.parent).map_err(fail)?;
        if !step_matches(relationship, instance, parent_dataset) {
            return Err(fail(InvariantViolation::UnknownRelationship));
        }
        let names = instance_names(dataset, keys);
        let prefix = self.claimed_prefix(&names, taken);
        let on = self
            .key_pairs(instance, parent_dataset, dataset, &prefix, relationship)
            .map_err(fail)?;
        let temporal = placed_coverage(
            relationship,
            model,
            |field| self.field_column(instance.parent, parent_dataset, field),
            |field| field_in(dataset, &prefix, field),
        )
        .map_err(fail)?;
        Ok(PlacedInstance {
            dataset,
            origin,
            relationship: step.relationship.clone(),
            prefix,
            on,
            temporal,
        })
    }

    /// The equalities of the `Join` of `instance` along `relationship`: each `from_columns`
    /// column of `parent` with its paired `to_columns` column of `dataset` under `prefix`.
    fn key_pairs(
        &self,
        instance: &JoinInstance,
        parent: &Dataset,
        dataset: &Dataset,
        prefix: &ColumnPrefix,
        relationship: &Relationship,
    ) -> Result<NonEmpty<JoinCondition>, InvariantViolation> {
        let pairs = relationship
            .from_columns
            .iter()
            .zip(&relationship.to_columns)
            .map(|(from, to)| {
                Ok(JoinCondition {
                    left: self.key_column(instance.parent, parent, from)?,
                    right: prefix.column(key_name(dataset, to).as_str()),
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        NonEmpty::new(pairs).ok_or(InvariantViolation::KeylessRelationship)
    }

    /// The prefix of [`Self::unique_prefix`] for the columns `names`, whose columns under it are
    /// then `taken`.
    fn claimed_prefix(
        &self,
        names: &[NormalizedName],
        taken: &mut BTreeSet<String>,
    ) -> ColumnPrefix {
        let prefix = self.unique_prefix(names, taken);
        taken.extend(
            names
                .iter()
                .map(|name| prefix.column(name.as_str()).as_str().to_owned()),
        );
        prefix
    }

    /// The short name of the next instance (E6-4.12), of bounded length whatever the length of
    /// its path and naming none of its relationships: `J`, the position of the instance in
    /// path order counted from 1, and `.`; then as many more `.` as needed while a column of
    /// `names` under it is `taken` or starts with the source prefix of the home dataset.
    fn unique_prefix(&self, names: &[NormalizedName], taken: &BTreeSet<String>) -> ColumnPrefix {
        let source = source_prefix(self.home);
        let collides = |text: &str| {
            names.iter().any(|name| {
                let column = format!("{text}{}", name.as_str());
                taken.contains(&column) || column.starts_with(&source)
            })
        };
        let mut text = format!("J{}.", self.instances.len().saturating_add(1));
        while collides(&text) {
            text.push('.');
        }
        ColumnPrefix::new(&text)
    }

    /// The join instances, in path order.
    pub(crate) fn instances(&self) -> &[PlacedInstance<'model>] {
        &self.instances
    }

    /// The name of the synthesized row identity: `menura.row_identity`, followed by as many
    /// `.` as make it differ from every column of the branch (E4-4.0f, E6-4.12).
    pub(crate) fn identity(&self) -> &ColumnName {
        &self.identity
    }

    /// The dataset of the instance `instance`; the home dataset for `None`.
    ///
    /// # Errors
    ///
    /// [`InvariantViolation::UnknownDataset`] for an instance the branch does not have.
    pub(crate) fn dataset(
        &self,
        instance: Option<InstanceId>,
    ) -> Result<&'model Dataset, InvariantViolation> {
        match instance {
            None => Ok(self.home),
            Some(id) => self
                .instances
                .get(id.index())
                .map(|placed| placed.dataset)
                .ok_or(InvariantViolation::UnknownDataset),
        }
    }

    /// The instance `element` is bound to; `None` for the home dataset (E3-4.2a).
    pub(crate) fn bound(&self, element: &QueryElement) -> Option<InstanceId> {
        self.branch.join_tree.bound_instance(element)
    }

    /// The plan column of `field`, read by `element` through the instance it is bound to.
    ///
    /// # Errors
    ///
    /// [`InvariantViolation::ForeignField`] when `field` is not a field of the dataset of
    /// that instance.
    pub(crate) fn element_column(
        &self,
        element: &QueryElement,
        field: &FieldPath,
    ) -> Result<ColumnName, InvariantViolation> {
        let instance = self.bound(element);
        let dataset = self.dataset(instance)?;
        if dataset.name != field.dataset {
            return Err(InvariantViolation::ForeignField);
        }
        self.field_column(instance, dataset, &field.field)
    }

    /// The plan column of the relationship key column `key` of `dataset`, the dataset of
    /// `instance`: the column of the field of that name, or else of the source column of that
    /// name (E0D-3.1).
    fn key_column(
        &self,
        instance: Option<InstanceId>,
        dataset: &Dataset,
        key: &NormalizedName,
    ) -> Result<ColumnName, InvariantViolation> {
        if dataset.field(key).is_some() {
            return self.field_column(instance, dataset, key);
        }
        let name = source_key(dataset, key);
        match instance.and_then(|id| self.instances.get(id.index())) {
            None if instance.is_none() => Ok(ColumnName::new(name.as_str())),
            None => Err(InvariantViolation::UnknownDataset),
            Some(placed) => Ok(placed.prefix.column(name.as_str())),
        }
    }

    /// The plan column of the field `field` of `dataset`, the dataset of `instance`.
    fn field_column(
        &self,
        instance: Option<InstanceId>,
        dataset: &Dataset,
        field: &NormalizedName,
    ) -> Result<ColumnName, InvariantViolation> {
        if dataset.field(field).is_none() {
            return Err(InvariantViolation::ForeignField);
        }
        match instance.and_then(|id| self.instances.get(id.index())) {
            None if instance.is_none() => Ok(ColumnName::new(field.as_str())),
            None => Err(InvariantViolation::UnknownDataset),
            Some(placed) => Ok(placed.prefix.column(field.as_str())),
        }
    }
}

/// Whether `relationship` is the relationship of the step of `instance`, from `parent`, with
/// as many `to_columns` as `from_columns`.
fn step_matches(relationship: &Relationship, instance: &JoinInstance, parent: &Dataset) -> bool {
    let step = &instance.step;
    relationship.from == step.from
        && relationship.to == step.to
        && parent.name == step.from
        && relationship.from_columns.len() == relationship.to_columns.len()
}

/// The column of the field `field` of `dataset` under `prefix`, the prefix of an instance of
/// `dataset`.
fn field_in(
    dataset: &Dataset,
    prefix: &ColumnPrefix,
    field: &NormalizedName,
) -> Result<ColumnName, InvariantViolation> {
    dataset
        .field(field)
        .map(|_| prefix.column(field.as_str()))
        .ok_or(InvariantViolation::ForeignField)
}

/// The name of the relationship key column `key` in a `Scan` of `dataset`, before any instance
/// prefix: the field name when `dataset` has that field, or else the [`source_key`] name
/// (E0D-3.1). A join instance reads it under its prefix; the home `Scan` and the `Scan`s of a
/// row-policy `SemiJoin` read it as is.
pub(crate) fn key_name(dataset: &Dataset, key: &NormalizedName) -> NormalizedName {
    if dataset.field(key).is_some() {
        key.clone()
    } else {
        source_key(dataset, key)
    }
}

/// The name of the source column `key` of `dataset` in a `Scan` of `dataset`: under the
/// [`source_prefix`] of `dataset`, as a dataset metric reads it (E0D-3.1, E6-4.12).
fn source_key(dataset: &Dataset, key: &NormalizedName) -> NormalizedName {
    NormalizedName::new(&format!("{}{}", source_prefix(dataset), key.as_str()))
}

/// The names an instance of `dataset` can project under its prefix: its fields, then the
/// [`source_key`] names of the relationship key columns of `dataset` that are not fields, in
/// the order of `keys`.
fn instance_names(dataset: &Dataset, keys: &RelationshipKeys) -> Vec<NormalizedName> {
    let mut names: Vec<NormalizedName> = dataset
        .fields
        .iter()
        .map(|field| field.name.clone())
        .collect();
    for key in keys.of_dataset(&dataset.name) {
        let name = key_name(dataset, key);
        if !names.contains(&name) {
            names.push(name);
        }
    }
    names
}

/// The relationship key columns of each dataset: for every relationship of the model, in
/// order, its `from_columns` for its `from` dataset, then its `to_columns` for its `to`
/// dataset. Built once per model, in the [`crate::PlanIndex`], so that placing an instance
/// never scans the model.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct RelationshipKeys(BTreeMap<NormalizedName, Vec<NormalizedName>>);

impl RelationshipKeys {
    /// The key columns of every dataset of `model`.
    pub(crate) fn of(model: &InternalModel) -> Self {
        let mut keys: BTreeMap<NormalizedName, Vec<NormalizedName>> = BTreeMap::new();
        for relationship in &model.parts().relationships {
            keys.entry(relationship.from.clone())
                .or_default()
                .extend(relationship.from_columns.iter().cloned());
            keys.entry(relationship.to.clone())
                .or_default()
                .extend(relationship.to_columns.iter().cloned());
        }
        Self(keys)
    }

    /// The key columns of `dataset`, in model order.
    fn of_dataset(&self, dataset: &NormalizedName) -> &[NormalizedName] {
        self.0.get(dataset).map_or(&[], Vec::as_slice)
    }
}

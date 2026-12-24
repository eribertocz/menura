//! The plan columns of a query with a join (E6-4.12): the first relation of `FROM` projects its
//! fields by normalized name, every other relation under the prefix of its exposed name, and
//! each measured instance has its own synthesized row identity (SQJ-5.1).

use std::collections::BTreeSet;

use menura_model::expression::Expression;
use menura_model::internal_model::{InternalModel, NormalizedName};
use menura_representations::bound_query::BoundJoins;
use menura_representations::names::{ColumnName, ColumnPrefix};

use crate::columns::column_reference;
use crate::error::InvariantViolation;
use crate::rewrite::rewrite;

/// The name of the synthesized row identity before it is made unique (E4-4.0f).
const IDENTITY: &str = "menura.row_identity";

/// The names of the columns of every relation of `FROM`.
#[derive(Debug, Clone)]
pub(super) struct RelationColumns {
    /// The prefix of each relation, `None` for the first one.
    prefixes: Vec<Option<ColumnPrefix>>,
    /// The synthesized row identity of each relation, used only for a measured instance.
    identities: Vec<ColumnName>,
    /// Every column name a field or a row identity takes.
    taken: BTreeSet<String>,
}

impl RelationColumns {
    /// The columns of the relations of `joins`: each relation after the first under the prefix
    /// `<exposed name>.`, which exposed names keep distinct (SQJ-2.3), and each row identity
    /// named so that it is no field column of the plan.
    pub(super) fn new(joins: &BoundJoins, model: &InternalModel) -> Self {
        let prefixes: Vec<Option<ColumnPrefix>> = joins
            .relations
            .iter()
            .enumerate()
            .map(|(position, relation)| {
                (position > 0).then(|| ColumnPrefix::new(&format!("{}.", relation.name.as_str())))
            })
            .collect();
        let mut taken: BTreeSet<String> = BTreeSet::new();
        for (relation, prefix) in joins.relations.iter().zip(&prefixes) {
            let Some(dataset) = model.dataset(&relation.dataset) else {
                continue;
            };
            for field in &dataset.fields {
                taken.insert(column_name(prefix.as_ref(), field.name.as_str()));
            }
        }
        let identities = prefixes
            .iter()
            .map(|prefix| {
                let mut name = column_name(prefix.as_ref(), IDENTITY);
                while taken.contains(&name) {
                    name.push('.');
                }
                taken.insert(name.clone());
                ColumnName::new(&name)
            })
            .collect();
        Self {
            prefixes,
            identities,
            taken,
        }
    }

    /// A synthesized column named after `base`, made unique so that it is no column of the
    /// plan: the period t of a `ToDate` or a `Window` (SQJ-5.9).
    pub(super) fn synthesized(&self, base: &str) -> ColumnName {
        let mut name = base.to_owned();
        while self.taken.contains(&name) {
            name.push('.');
        }
        ColumnName::new(&name)
    }

    /// The prefix of the relation at `position`; `None` for the first one.
    pub(super) fn prefix(&self, position: usize) -> Option<&ColumnPrefix> {
        self.prefixes.get(position).and_then(Option::as_ref)
    }

    /// The row identity of the relation at `position`.
    pub(super) fn identity(&self, position: usize) -> Option<&ColumnName> {
        self.identities.get(position)
    }

    /// The relation at `position` whose columns `name` is one of: the relation whose prefix it
    /// starts with, else the first relation.
    pub(super) fn owner(&self, name: &str) -> usize {
        self.prefixes
            .iter()
            .position(|prefix| {
                prefix
                    .as_ref()
                    .is_some_and(|prefix| prefix.field(name).is_some())
            })
            .unwrap_or(0)
    }

    /// `expression`, in relation form, over the plan columns: each reference becomes the
    /// unqualified reference to the column of its field in its relation.
    ///
    /// # Errors
    ///
    /// [`InvariantViolation::ForeignField`] for a reference whose qualifier names no relation of
    /// `joins`, and [`InvariantViolation::EmptyName`] for an empty name.
    pub(super) fn over_columns(
        &self,
        expression: &Expression,
        joins: &BoundJoins,
    ) -> Result<Expression, InvariantViolation> {
        rewrite(expression, &mut |node| match node {
            Expression::Reference(reference) => {
                let qualifier = reference
                    .qualifier
                    .as_ref()
                    .ok_or(InvariantViolation::ForeignField)?;
                let position = joins
                    .relation_named(qualifier.text())
                    .ok_or(InvariantViolation::ForeignField)?;
                let name = column_name(self.prefix(position), reference.name.text());
                column_reference(&name).map(Some)
            }
            _ => Ok(None),
        })
    }

    /// `expression`, over the columns of the `Scan` of the first relation, over the columns of
    /// the relation at `position` instead: each column reference under its prefix.
    ///
    /// # Errors
    ///
    /// [`InvariantViolation::EmptyName`] for an empty name.
    pub(super) fn moved(
        &self,
        expression: &Expression,
        position: usize,
    ) -> Result<Expression, InvariantViolation> {
        let Some(prefix) = self.prefix(position) else {
            return Ok(expression.clone());
        };
        rewrite(expression, &mut |node| match node {
            Expression::Reference(reference) => {
                column_reference(prefix.column(reference.name.text()).as_str()).map(Some)
            }
            _ => Ok(None),
        })
    }

    /// The columns of `read` the relation at `position` reads, with their prefix.
    pub(super) fn reads_of(&self, read: &[NormalizedName], position: usize) -> Vec<NormalizedName> {
        read.iter()
            .filter(|name| self.owner(name.as_str()) == position)
            .cloned()
            .collect()
    }
}

/// The column of the field or name `field` under `prefix`.
fn column_name(prefix: Option<&ColumnPrefix>, field: &str) -> String {
    match prefix {
        Some(prefix) => prefix.column(field).as_str().to_owned(),
        None => field.to_owned(),
    }
}

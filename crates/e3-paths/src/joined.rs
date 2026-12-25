//! The branches of a SQL-form query with a join (SQJ-4): no path resolution, one branch per
//! measured instance, and a key branch when every measured instance is paddable.

use std::collections::BTreeMap;

use menura_model::expression::{Expression, Identifier, Reference};
use menura_model::internal_model::{DeclaredAdditivity, InternalModel, NormalizedName};
use menura_representations::bound_query::{BoundJoins, BoundMetricKind, BoundQuery, MetricPath};
use menura_representations::paths::{Branch, BranchKind, Branches, ComponentKey, JoinTree};

use crate::derived::{ExpansionFailure, joined_components};
use crate::error::PathError;
use crate::followed::followed_joins;
use crate::violation::InvariantViolation;

/// The branches of `query`, whose relations and joins are `joins` (SQJ-4.1 to SQJ-4.8): for
/// each measured instance, in `FROM` order, the branch of the components of every metric read
/// through it that is not semi-additive, when there is one, then one branch per semi-additive
/// metric read through it, by normalized name, each of kind [`BranchKind::Relation`] (E4 tells
/// them apart by the metric of their components); then the key branch when the query has
/// dimensions and every measured instance is paddable. Each join follows the relationships of
/// SQJ-4.2. E3-3, E3-5 and E2-5 rows 13 to 17 never apply (SQJ-4.1).
///
/// # Errors
///
/// [`PathError::Invariant`] for a metric whose components cannot be read from `model`, which E2
/// never lets through.
pub(crate) fn joined_branches(
    query: &BoundQuery,
    joins: &BoundJoins,
    model: &InternalModel,
) -> Result<Branches, PathError> {
    let measured = measured_components(query, joins, model)?;
    let mut branches = Vec::new();

    for ((position, _), components) in &measured {
        branches.push(Branch {
            home: relation_dataset(joins, *position)?,
            kind: BranchKind::Relation {
                position: *position,
            },
            components: components.clone(),
            join_tree: JoinTree::default(),
        });
    }
    let paddable = joins.paddable();
    let has_dimensions = query.columns().dimensions().next().is_some();
    let all_paddable = measured
        .keys()
        .all(|(position, _)| paddable.get(*position).copied().unwrap_or(false));
    if has_dimensions && all_paddable {
        branches.push(Branch {
            home: relation_dataset(joins, 0)?,
            kind: BranchKind::Keys,
            components: Vec::new(),
            join_tree: JoinTree::default(),
        });
    }
    Ok(Branches::joined(
        branches,
        followed_joins(query, joins, model),
    ))
}

/// The branch of a component: the position in `FROM` of the relation it is read through, and
/// the normalized name of its base metric when that metric is semi-additive, so that the plain
/// branch of an instance comes before its semi-additive branches, ordered by name (SQJ-4.8).
type BranchKey = (usize, Option<NormalizedName>);

/// The components of every metric of `query`, in [`ComponentKey`] order, by their branch: the
/// relation each is read through (SQJ-4.3) and, for a semi-additive base metric, that metric
/// (SQJ-4.8).
fn measured_components(
    query: &BoundQuery,
    joins: &BoundJoins,
    model: &InternalModel,
) -> Result<BTreeMap<BranchKey, Vec<ComponentKey>>, PathError> {
    let mut measured: BTreeMap<BranchKey, Vec<ComponentKey>> = BTreeMap::new();
    for (position, metric) in query.columns().metrics().enumerate() {
        let failed = |failure| match failure {
            ExpansionFailure::UnknownMetric => InvariantViolation::UnclassifiedMetric {
                origin: metric.origin.clone(),
            },
            ExpansionFailure::Cycle => InvariantViolation::DerivedCycle {
                origin: metric.origin.clone(),
            },
        };
        let formula =
            metric_formula(&metric.kind).ok_or_else(|| InvariantViolation::UnclassifiedMetric {
                origin: metric.origin.clone(),
            })?;
        let relations = joins
            .metric_relations
            .get(position)
            .map_or(&[][..], Vec::as_slice);
        let components = joined_components(&formula, relations, model).map_err(failed)?;
        for (index, component) in components.iter().enumerate() {
            let relation = component.relation.unwrap_or_default();
            let semi_additive = matches!(
                component.metric.declared_additivity,
                Some(DeclaredAdditivity::SemiAdditive(_))
            )
            .then(|| component.metric.name.clone());
            measured
                .entry((relation, semi_additive))
                .or_default()
                .push(ComponentKey {
                    metric: position,
                    component: index,
                });
        }
    }
    Ok(measured)
}

/// The dataset of the relation at `position` of `FROM`.
fn relation_dataset(joins: &BoundJoins, position: usize) -> Result<NormalizedName, PathError> {
    joins
        .relations
        .get(position)
        .map(|relation| relation.dataset.clone())
        .ok_or_else(|| InvariantViolation::NoMetricAndNoDimension.into())
}

/// The formula of a metric as its `AGG(…)` terms read it: an inline metric's own, and
/// `AGG(<path>)` for a metric that is one reference.
pub(crate) fn metric_formula(kind: &BoundMetricKind) -> Option<Expression> {
    match kind {
        BoundMetricKind::Inline(formula) => Some(formula.clone()),
        BoundMetricKind::Grouping(_) => None,
        BoundMetricKind::Reference(path) => {
            let (qualifier, metric) = match path {
                MetricPath::SemanticModel(metric) => (None, metric),
                MetricPath::Dataset { dataset, metric } => {
                    (Some(Identifier::delimited(dataset.as_str())?), metric)
                }
            };
            Some(Expression::MetricAggregate(Reference {
                qualifier,
                name: Identifier::delimited(metric.as_str())?,
            }))
        }
    }
}

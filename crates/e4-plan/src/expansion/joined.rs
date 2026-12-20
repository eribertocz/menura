//! The expansion of a metric of a SQL-form query with a join, whose `AGG(…)` terms are each
//! read through a relation of `FROM` (SQJ-4.3).

use menura_model::expression::Expression;
use menura_model::internal_model::InternalModel;
use menura_representations::bound_query::MetricPath;

use super::metric_key::{MetricKey, derived_formula, find};
use super::{ContextSite, ExpandedMetric, Expansion};
use crate::error::InvariantViolation;

/// A metric of a query with a join, expanded at `position` among the metrics of the query
/// (SQJ-4.3): a metric that is one reference, `path`, is read through the one relation of
/// `relations`; an inline `formula` reads each `AGG(…)` term through the relation of
/// `relations` at its position in written order, and its inputs are expanded once per relation.
///
/// # Errors
///
/// As [`expand`] and [`expand_inline`]; [`InvariantViolation::ComponentMismatch`] when
/// `relations` does not hold one relation per term.
pub(crate) fn expand_joined<'model>(
    metric: JoinedMetric<'_>,
    relations: &[usize],
    position: usize,
    model: &'model InternalModel,
    contexts: ContextSite<'_, '_>,
) -> Result<ExpandedMetric<'model>, InvariantViolation> {
    let mut expansion = Expansion::new(model, position, contexts);
    match metric {
        JoinedMetric::Reference(path) => {
            expansion.relation = relations.first().copied();
            let key = MetricKey::of_path(path);
            let found = find(&key, model).ok_or(InvariantViolation::UnknownMetric)?;
            let value = expansion.expand(key)?;
            Ok(ExpandedMetric {
                components: expansion.components,
                inputs: expansion.inputs,
                expression: value.expression,
                derived: derived_formula(found),
            })
        }
        JoinedMetric::Inline(formula) => {
            expansion.terms = Some(relations.iter().rev().copied().collect());
            let value = expansion.formula(formula)?;
            if expansion
                .terms
                .as_ref()
                .is_some_and(|left| !left.is_empty())
            {
                return Err(InvariantViolation::ComponentMismatch);
            }
            Ok(ExpandedMetric {
                components: expansion.components,
                inputs: expansion.inputs,
                expression: value.expression,
                derived: None,
            })
        }
    }
}

/// A metric of a query with a join, as [`expand_joined`] reads it.
#[derive(Debug, Clone, Copy)]
pub(crate) enum JoinedMetric<'metric> {
    /// A metric of the model.
    Reference(&'metric MetricPath),
    /// An inline formula over `AGG(…)` terms.
    Inline(&'metric Expression),
}

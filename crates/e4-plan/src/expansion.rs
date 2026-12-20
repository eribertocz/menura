//! The expansion of a metric into its base components and its expression over them: a
//! derived metric is replaced by the components of its inputs, down to metrics that are not
//! derived, and its formula by the expressions of those inputs (DER-2.1, DER-2.4, DER-4.1).
//!
//! The order of the base components is the order of E3: for a metric that is not derived,
//! its own components in written order (E0G-1.1); for a derived metric, the components of
//! each input in the order its `AGG(…)` terms are written, each input expanded once.
//!
//! Each division follows the rule of the derived metric whose formula writes it (DER-3.1), so
//! a formula never inlines another formula: an input whose value is more than one component
//! column is computed as an input column of its own, one level of derivation per `Project`
//! below the final one (E6-4.6a).
//!
//! A context metric is expanded like a derived metric that reads its base (E4-8.1), and the
//! base is expanded once more over the columns that the `Lookup` of its context query attaches
//! (E4-8.7); its value combines the two as its modifier states (E4-8.3).

mod metric_key;

use menura_contracts::types::common::LogicalType;
use menura_model::expression::{BinaryOperator, Expression};
use menura_model::internal_model::{Component, ContextModifier, InternalModel, Metric, ValueType};
use menura_representations::bound_query::MetricPath;
use menura_representations::logical_plan::DerivedFormula;
use menura_representations::names::ColumnName;
use menura_representations::origin::QueryLocation;

use crate::columns::{column_reference, component_column, context_component_column, input_column};
use crate::context::ContextRegistry;
use crate::error::InvariantViolation;
use crate::rewrite::rewrite;
use metric_key::{MetricKey, derived_formula, find, is_derived};

/// Where the context queries of the metrics of a query are registered (E4-8.8), and where the
/// query metric being expanded is written.
pub(crate) struct ContextSite<'site, 'query> {
    /// The context queries found so far.
    pub(crate) registry: &'site mut ContextRegistry<'query>,
    /// Where the query metric being expanded is written.
    pub(crate) origin: &'site QueryLocation,
}

/// Which columns the base components of an expansion read.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Naming {
    /// The components at the result rows (E4-8.1).
    Query,
    /// The components a `Lookup` attaches from the context query at this position (E4-8.7).
    Context(usize),
}

/// One base component of an expanded metric.
pub(crate) struct BaseComponent<'model> {
    /// The metric that is not derived whose expression it belongs to.
    pub(crate) metric: &'model Metric,
    /// The component.
    pub(crate) component: &'model Component,
    /// Whether that metric is a dataset metric, whose `source.` references read source
    /// columns (E0D-3).
    pub(crate) in_dataset_metric: bool,
}

/// An input as an expansion keeps it: the metric, and in a query with a join the relation it
/// is read through, so that one metric read through two relations is two inputs (SQJ-4.3).
type InputKey = (MetricKey, Option<usize>);

/// The value of an input of a derived metric, computed in a `Project` below the final one.
pub(crate) struct InputColumn {
    /// The `Project` that computes it: 0 for the first above the components, and one more
    /// than the highest level of the input columns its expression reads.
    pub(crate) level: usize,
    /// Its column.
    pub(crate) name: ColumnName,
    /// Its expression over the component columns and the input columns of lower levels.
    pub(crate) expression: Expression,
    /// The derived metric whose formula it is, when the input is a derived metric with
    /// `on_division_by_zero` (DER-3.1).
    pub(crate) derived: Option<DerivedFormula>,
    /// Its result type, as E0.f typed the input metric.
    pub(crate) logical_type: LogicalType,
    /// Whether it can be NULL.
    pub(crate) nullable: bool,
}

/// A metric of the query, expanded.
pub(crate) struct ExpandedMetric<'model> {
    /// Its base components, in expansion order.
    pub(crate) components: Vec<BaseComponent<'model>>,
    /// The input columns it reads, in the order they are found.
    pub(crate) inputs: Vec<InputColumn>,
    /// Its expression over the columns of its components and inputs: the column of base
    /// component `i` is [`component_column`] of the metric's position and `i`.
    pub(crate) expression: Expression,
    /// The derived metric whose formula it is, when it is a derived metric with
    /// `on_division_by_zero` (DER-3.1).
    pub(crate) derived: Option<DerivedFormula>,
}

/// The metric `path` names, expanded, at `position` among the metrics of the query.
///
/// # Errors
///
/// [`InvariantViolation::UnknownMetric`] for a metric, or an input, the model does not have
/// or did not classify; [`InvariantViolation::DerivedCycle`] for inputs that lead back to a
/// derived metric; [`InvariantViolation::ComponentMismatch`] for a metric without an
/// expression or whose aggregates do not match its components;
/// [`InvariantViolation::UntypedExpression`] for an input without a type; and
/// [`InvariantViolation::ContextMetric`] for a context or window metric read by the base of
/// another.
pub(crate) fn expand<'model>(
    path: &MetricPath,
    position: usize,
    model: &'model InternalModel,
    contexts: ContextSite<'_, '_>,
) -> Result<ExpandedMetric<'model>, InvariantViolation> {
    let mut expansion = Expansion::new(model, position, contexts);
    let key = MetricKey::of_path(path);
    let metric = find(&key, model).ok_or(InvariantViolation::UnknownMetric)?;
    let value = expansion.expand(key)?;
    Ok(ExpandedMetric {
        components: expansion.components,
        inputs: expansion.inputs,
        expression: value.expression,
        derived: derived_formula(metric),
    })
}

/// The inline metric `formula` of the SQL form, expanded at `position` among the metrics of
/// the query as a derived metric with that formula would be (E1-4.2): each `AGG(…)` term is an
/// input, and its divisions follow the rule of every expression that is not a derived metric,
/// division by zero yields NULL (E0F-6.1, DEV-6).
///
/// # Errors
///
/// As [`expand`] for the metrics of its `AGG(…)` terms.
pub(crate) fn expand_inline<'model>(
    formula: &Expression,
    position: usize,
    model: &'model InternalModel,
    contexts: ContextSite<'_, '_>,
) -> Result<ExpandedMetric<'model>, InvariantViolation> {
    let mut expansion = Expansion::new(model, position, contexts);
    let value = expansion.formula(formula)?;
    Ok(ExpandedMetric {
        components: expansion.components,
        inputs: expansion.inputs,
        expression: value.expression,
        derived: None,
    })
}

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

/// The value of a metric: its expression, and the highest level of the input columns it
/// reads, if any.
#[derive(Clone)]
struct Value {
    expression: Expression,
    reads: Option<usize>,
}

/// The state of one expansion.
struct Expansion<'model, 'site, 'query> {
    model: &'model InternalModel,
    position: usize,
    contexts: ContextSite<'site, 'query>,
    /// The columns its base components read now.
    naming: Naming,
    /// The derived metrics being expanded, outermost first.
    chain: Vec<InputKey>,
    /// The inputs already expanded, with their values.
    expanded: Vec<(InputKey, Value)>,
    /// The base components found so far.
    components: Vec<BaseComponent<'model>>,
    /// The input columns found so far.
    inputs: Vec<InputColumn>,
    /// In a query with a join, the relation the current term is read through (SQJ-4.3).
    relation: Option<usize>,
    /// In an inline metric of a query with a join, the relations of the `AGG(…)` terms of the
    /// formula not read yet, the next one last.
    terms: Option<Vec<usize>>,
}

impl<'model, 'site, 'query> Expansion<'model, 'site, 'query> {
    fn new(
        model: &'model InternalModel,
        position: usize,
        contexts: ContextSite<'site, 'query>,
    ) -> Self {
        Self {
            model,
            position,
            contexts,
            naming: Naming::Query,
            chain: Vec::new(),
            expanded: Vec::new(),
            components: Vec::new(),
            inputs: Vec::new(),
            relation: None,
            terms: None,
        }
    }

    /// The value of the metric `key` over the columns of its components and inputs.
    fn expand(&mut self, key: MetricKey) -> Result<Value, InvariantViolation> {
        let metric = find(&key, self.model).ok_or(InvariantViolation::UnknownMetric)?;
        let expression = metric
            .expression
            .as_ref()
            .ok_or(InvariantViolation::ComponentMismatch)?;
        if metric.context.is_some() || metric.window.is_some() {
            return self.context(metric, expression);
        }
        if !is_derived(expression) {
            let expression = self.base(metric, key.dataset.is_some(), expression)?;
            return Ok(Value {
                expression,
                reads: None,
            });
        }
        self.chain.push((key, self.relation));
        let value = self.formula(expression)?;
        self.chain.pop();
        Ok(value)
    }

    /// The value of the context metric `metric`, whose expression `AGG(<base>)` is
    /// `expression`, from the base at the result rows (E4-8.1) and the base in its context
    /// query, whose components a `Lookup` attaches (E4-8.7). A `share_of_total` divides the
    /// first by the second, a 64-bit float that is NULL when either is NULL or the divisor is
    /// zero (E4-8.3, CTX-3.4, E6-4.6); a `period_to_date`, a `prior_period` and a window
    /// metric are the second (E4-8.4, E4-8.5, WIN-6.1).
    fn context(
        &mut self,
        metric: &Metric,
        expression: &Expression,
    ) -> Result<Value, InvariantViolation> {
        if self.naming != Naming::Query {
            return Err(InvariantViolation::ContextMetric);
        }
        let Expression::MetricAggregate(reference) = expression else {
            return Err(InvariantViolation::ContextMetric);
        };
        let base = MetricKey::of_term(reference);
        let index = self
            .contexts
            .registry
            .register(metric, base.path(), self.contexts.origin)?;
        let at_result = self.input(base.clone())?;
        let in_context = self.in_context(base, index)?;
        let is_share = metric
            .context
            .as_ref()
            .is_some_and(|context| matches!(context.modifier, ContextModifier::ShareOfTotal(_)));
        if !is_share {
            return Ok(in_context);
        }
        Ok(Value {
            expression: Expression::Binary {
                operator: BinaryOperator::Divide,
                left: Box::new(at_result.expression),
                right: Box::new(in_context.expression),
            },
            reads: at_result.reads.max(in_context.reads),
        })
    }

    /// The value of `base` over the components that the `Lookup` of the context query at
    /// `index` attaches: expanded afresh, its components read under the names of that
    /// `Lookup`, and its input columns computed after it.
    fn in_context(&mut self, base: MetricKey, index: usize) -> Result<Value, InvariantViolation> {
        let expanded = std::mem::take(&mut self.expanded);
        let components = std::mem::take(&mut self.components);
        self.naming = Naming::Context(index);
        let value = self.input(base);
        self.naming = Naming::Query;
        self.expanded = expanded;
        self.components = components;
        value
    }

    /// The column of the base component at `position` in the current naming.
    fn component_column(&self, position: usize) -> ColumnName {
        match self.naming {
            Naming::Query => component_column(self.position, position),
            Naming::Context(index) => context_component_column(index, position),
        }
    }

    /// The value of the derived formula `expression`, with each `AGG(…)` term replaced by the
    /// value of its input.
    fn formula(&mut self, expression: &Expression) -> Result<Value, InvariantViolation> {
        let mut reads = None;
        let formula = rewrite(expression, &mut |node| match node {
            Expression::MetricAggregate(reference) => {
                if self.chain.is_empty()
                    && let Some(terms) = &mut self.terms
                {
                    self.relation = Some(terms.pop().ok_or(InvariantViolation::ComponentMismatch)?);
                }
                let input = self.input(MetricKey::of_term(reference))?;
                reads = reads.max(input.reads);
                Ok(Some(input.expression))
            }
            _ => Ok(None),
        })?;
        Ok(Value {
            expression: formula,
            reads,
        })
    }

    /// The value of the input `key` of a derived metric, expanded once: one component column
    /// is read directly, and any other value is computed as an input column of its own.
    fn input(&mut self, key: MetricKey) -> Result<Value, InvariantViolation> {
        let input_key = (key, self.relation);
        if self.chain.contains(&input_key) {
            return Err(InvariantViolation::DerivedCycle);
        }
        if let Some((_, value)) = self.expanded.iter().find(|(known, _)| known == &input_key) {
            return Ok(value.clone());
        }
        let metric = find(&input_key.0, self.model).ok_or(InvariantViolation::UnknownMetric)?;
        let value = self.expand(input_key.0.clone())?;
        let value = if matches!(value.expression, Expression::Reference(_)) {
            value
        } else {
            self.input_column(metric, value)?
        };
        self.expanded.push((input_key, value.clone()));
        Ok(value)
    }

    /// The input column that computes `value`, the value of the input `metric`, and the
    /// reference to it.
    fn input_column(&mut self, metric: &Metric, value: Value) -> Result<Value, InvariantViolation> {
        let typed = metric
            .typed
            .as_ref()
            .ok_or(InvariantViolation::UntypedExpression)?;
        let ValueType::Logical(logical_type) = &typed.value_type else {
            return Err(InvariantViolation::UntypedExpression);
        };
        let level = value.reads.map_or(0, |read| read + 1);
        let name = input_column(self.position, self.inputs.len());
        let reference = column_reference(name.as_str())?;
        self.inputs.push(InputColumn {
            level,
            name,
            expression: value.expression,
            derived: derived_formula(metric),
            logical_type: logical_type.clone(),
            nullable: typed.nullable,
        });
        Ok(Value {
            expression: reference,
            reads: Some(level),
        })
    }

    /// The expression of the metric that is not derived, `metric`, with each aggregate
    /// replaced by the column of its component (E0G-1.1).
    fn base(
        &mut self,
        metric: &'model Metric,
        in_dataset_metric: bool,
        expression: &Expression,
    ) -> Result<Expression, InvariantViolation> {
        let own = &metric
            .classification
            .as_ref()
            .ok_or(InvariantViolation::UnknownMetric)?
            .components;
        let first = self.components.len();
        let mut next = 0;
        let evaluated = rewrite(expression, &mut |node| {
            let Expression::Aggregate { .. } = node else {
                return Ok(None);
            };
            let component = own.get(next).ok_or(InvariantViolation::ComponentMismatch)?;
            self.components.push(BaseComponent {
                metric,
                component,
                in_dataset_metric,
            });
            let column = self.component_column(first + next);
            next += 1;
            column_reference(column.as_str()).map(Some)
        })?;
        if next != own.len() {
            return Err(InvariantViolation::ComponentMismatch);
        }
        Ok(evaluated)
    }
}

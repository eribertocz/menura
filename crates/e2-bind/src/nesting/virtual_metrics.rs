//! The metrics of a virtual dataset: the ordinary aggregates of the block that reads it, each
//! typed as E0F types the same call in a metric (SQN-4.1) and classified with one component
//! over the dataset. A raw branch is never given a summary (SQN-7.1): a virtual dataset has
//! none, and its metrics are non-additive and not recomposable.

use super::types::VirtualMetric;
use menura_expressions::typing::{
    Aggregates, ExpressionType, Stop, Typed, TypingScope, type_expression,
};
use menura_model::expression::{AggregateCall, Expression, SimpleAggregate};
use menura_model::internal_model::{
    Additivity, Component, DecomposabilityClass, Descriptions, Field, Metric, MetricClassification,
    NormalizedName, SourceLocation, TypedValue, ValueType,
};

/// The metric of the virtual dataset `dataset`, whose fields are `fields`, for `metric`,
/// declared at `location`. Its type is `None` when its expression cannot be typed over the
/// fields, which the binding of the reading block then reports.
#[must_use]
pub fn virtual_metric(
    metric: &VirtualMetric,
    dataset: &NormalizedName,
    fields: &[Field],
    location: &SourceLocation,
) -> Metric {
    let resolve = |reference: &menura_model::expression::Reference| {
        let name = NormalizedName::new(reference.name.text());
        fields
            .iter()
            .find(|field| field.name == name)
            .and_then(|field| field.typed.as_ref())
            .map(typed)
            .ok_or(Stop::ReportedElsewhere)
    };
    let scope = TypingScope::new(&resolve, Aggregates::Allowed);
    let typed = type_expression(&metric.expression, &scope)
        .ok()
        .and_then(|typed| match typed.value_type {
            ExpressionType::Value(logical) => Some(TypedValue {
                value_type: ValueType::Logical(logical),
                nullable: typed.nullable,
            }),
            ExpressionType::Null => None,
        });
    Metric {
        name: NormalizedName::new(&metric.name),
        expression: Some(metric.expression.clone()),
        typed,
        classification: classification(&metric.expression, dataset),
        declared_additivity: None,
        derived: None,
        context: None,
        window: None,
        descriptions: Descriptions::default(),
        query_errors: Vec::new(),
        location: location.clone(),
    }
}

/// The type of a field typed `value`.
fn typed(value: &TypedValue) -> Typed {
    Typed {
        value_type: match &value.value_type {
            ValueType::Logical(logical) => ExpressionType::Value(logical.clone()),
            ValueType::Null => ExpressionType::Null,
        },
        nullable: value.nullable,
    }
}

/// The classification of `expression`, one aggregate call over `dataset`.
fn classification(
    expression: &Expression,
    dataset: &NormalizedName,
) -> Option<MetricClassification> {
    let Expression::Aggregate { call, filter } = expression else {
        return None;
    };
    Some(MetricClassification {
        components: vec![Component {
            call: call.clone(),
            filter: filter.as_deref().cloned(),
            home_dataset: dataset.clone(),
            class: class(call),
        }],
        inputs: Vec::new(),
        home_datasets: vec![dataset.clone()],
        additivity: Additivity::NonAdditive,
        recomposable: false,
    })
}

/// The decomposability class of `call` (E0G-3).
fn class(call: &AggregateCall) -> DecomposabilityClass {
    match call {
        AggregateCall::CountRows
        | AggregateCall::Simple {
            function:
                SimpleAggregate::Sum
                | SimpleAggregate::Count
                | SimpleAggregate::Minimum
                | SimpleAggregate::Maximum,
            ..
        } => DecomposabilityClass::Distributive,
        AggregateCall::Simple {
            function: SimpleAggregate::Median,
            ..
        }
        | AggregateCall::Distinct { .. }
        | AggregateCall::Percentile { .. } => DecomposabilityClass::Holistic,
        AggregateCall::Simple { .. } => DecomposabilityClass::Algebraic,
    }
}

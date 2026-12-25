//! The virtual datasets a block reads: one per nested query, with one field per visible output
//! column of its plan, read by every user, without row policy (SQN-4.6, SQN-4.10).

use menura_e2_bind::{VirtualRelation, virtual_metric};
use menura_model::internal_model::{
    AccessMode, Dataset, DatasetAccess, Descriptions, Field, SourceLocation, TypedValue, ValueType,
};
use menura_representations::logical_plan::PlanNode;

/// The virtual dataset of `relation`, whose nested query has the plan `plan`. Its fields are
/// ordered by name, as the fields of every dataset of a model are.
pub(super) fn virtual_dataset(relation: &VirtualRelation, plan: &PlanNode) -> Dataset {
    let location = SourceLocation {
        pointer: "/sql".to_owned(),
        line: 1,
        column: 1,
    };
    let mut fields: Vec<Field> = relation
        .field_names()
        .into_iter()
        .zip(plan.schema().columns())
        .map(|(name, column)| Field {
            name,
            expression: None,
            typed: Some(TypedValue {
                value_type: ValueType::Logical(column.logical_type.clone()),
                nullable: column.nullable,
            }),
            is_time: Some(false),
            descriptions: Descriptions::default(),
            query_errors: Vec::new(),
            location: location.clone(),
        })
        .collect();
    fields.sort_by(|left, right| left.name.cmp(&right.name));
    let metrics = relation
        .metrics
        .iter()
        .map(|metric| virtual_metric(metric, &relation.dataset, &fields, &location))
        .collect();
    Dataset {
        name: relation.dataset.clone(),
        source: relation.dataset.as_str().to_owned(),
        fields,
        metrics,
        primary_key: Vec::new(),
        unique_keys: Vec::new(),
        access: Some(DatasetAccess {
            mode: AccessMode::Authenticated,
            fields: Vec::new(),
        }),
        row_policies: menura_model::internal_model::RowPolicies::default(),
        populations: Vec::new(),
        summary: false,
        descriptions: Descriptions::default(),
        query_errors: Vec::new(),
        location,
    }
}

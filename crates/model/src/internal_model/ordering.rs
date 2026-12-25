//! The order of the collections of an internal model (E0H-1.4), established when the model is
//! sealed, so that every reader, and every lookup by name, can rely on it.

use super::ModelParts;
use super::dataset::Dataset;

/// `parts` with every collection of named elements ordered by normalized name (E0H-1.4),
/// the summaries by summary dataset name, and the unusable elements by kind, then by
/// qualified name. Each sort is stable, so parts already in that order are kept as they are.
pub(super) fn ordered(mut parts: ModelParts) -> ModelParts {
    parts
        .datasets
        .sort_by(|left, right| left.name.cmp(&right.name));
    parts.datasets.iter_mut().for_each(order_dataset);
    parts
        .relationships
        .sort_by(|left, right| left.name.cmp(&right.name));
    parts
        .metrics
        .sort_by(|left, right| left.name.cmp(&right.name));
    parts
        .summaries
        .sort_by(|left, right| left.dataset.cmp(&right.dataset));
    parts
        .unusable
        .sort_by(|left, right| (left.kind, &left.name).cmp(&(right.kind, &right.name)));
    parts
}

/// `dataset` with its fields, metrics and populations ordered by name; its row policies are
/// ordered by their type.
fn order_dataset(dataset: &mut Dataset) {
    dataset
        .fields
        .sort_by(|left, right| left.name.cmp(&right.name));
    dataset
        .metrics
        .sort_by(|left, right| left.name.cmp(&right.name));
    dataset
        .populations
        .sort_by(|left, right| left.name.cmp(&right.name));
}

#[cfg(test)]
mod tests {
    use menura_contracts::Sha256Hash;

    use super::super::{
        Dataset, Descriptions, InternalModel, ModelParts, NormalizedName, Reachability,
        RelationshipGraph, RowPolicy, SourceLocation,
    };

    fn location() -> SourceLocation {
        SourceLocation {
            pointer: String::new(),
            line: 1,
            column: 1,
        }
    }

    fn policy(name: &str) -> RowPolicy {
        RowPolicy {
            name: name.to_owned(),
            condition: None,
            roles: None,
            exempt_roles: None,
            id: None,
            location: location(),
        }
    }

    fn dataset(name: &str, policies: &[&str]) -> Dataset {
        Dataset {
            name: NormalizedName::new(name),
            source: String::new(),
            fields: Vec::new(),
            metrics: Vec::new(),
            primary_key: Vec::new(),
            unique_keys: Vec::new(),
            access: None,
            row_policies: policies.iter().map(|name| policy(name)).collect(),
            populations: Vec::new(),
            summary: false,
            descriptions: Descriptions::default(),
            query_errors: Vec::new(),
            location: location(),
        }
    }

    fn model(datasets: Vec<Dataset>) -> InternalModel {
        let parts = ModelParts {
            name: NormalizedName::new("M"),
            descriptions: Descriptions::default(),
            datasets,
            relationships: Vec::new(),
            graph: RelationshipGraph {
                edges: Vec::new(),
                reachability: Reachability::default(),
                several_paths: Vec::new(),
            },
            metrics: Vec::new(),
            security_context: None,
            summaries: Vec::new(),
            checks: Vec::new(),
            unusable: Vec::new(),
            warnings: Vec::new(),
        };
        InternalModel::new(parts, Sha256Hash::try_from("0".repeat(64)).expect("a hash"))
    }

    #[test]
    fn e0h_1_4_the_model_orders_datasets_and_row_policies_by_name() {
        let model = model(vec![dataset("B", &["z", "a"]), dataset("A", &[])]);
        let names: Vec<&str> = model
            .parts()
            .datasets
            .iter()
            .map(|dataset| dataset.name.as_str())
            .collect();
        assert_eq!(names, ["A", "B"]);
        let policies: Vec<&str> = model
            .dataset(&NormalizedName::new("B"))
            .expect("dataset B")
            .row_policies
            .iter()
            .map(|policy| policy.name.as_str())
            .collect();
        assert_eq!(policies, ["a", "z"]);
    }
}

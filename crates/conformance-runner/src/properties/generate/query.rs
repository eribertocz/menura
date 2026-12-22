//! The query of a generated input set: the JSON form (QRY-3) three times in four, the SQL form
//! (QRY-5) otherwise.

use crate::properties::generate::values::value;
use crate::properties::input::{
    Dataset, DimensionFilter, Field, Metric, Operator, Query, Relationship,
};
use crate::properties::random::Random;

const OPERATORS: [Operator; 4] = [
    Operator::Equal,
    Operator::NotEqual,
    Operator::Less,
    Operator::GreaterOrEqual,
];

/// A query over the generated model.
pub(super) fn query(
    random: &mut Random,
    datasets: &[Dataset],
    relationships: &[Relationship],
    metrics: &[Metric],
) -> Query {
    let home = &datasets[random.below(datasets.len())];
    if random.chance(1, 4) {
        sql_query(random, home, metrics)
    } else {
        semantic_query(random, home, datasets, relationships, metrics)
    }
}

/// `SELECT t.<fields>, AGG(t.<metric>) … FROM generated.<home> AS t GROUP BY t.<fields>`, with
/// 1 or 2 fields of `home` and 1 or 2 of its metrics.
fn sql_query(random: &mut Random, home: &Dataset, metrics: &[Metric]) -> Query {
    let fields: Vec<String> = data_fields(home)
        .iter()
        .map(|field| field.name.clone())
        .collect();
    let mut group_by = random.subset(&fields);
    if group_by.is_empty() {
        group_by.extend(random.pick(&fields).cloned());
    }
    Query::Sql {
        dataset: home.name.clone(),
        group_by,
        metrics: some_metrics(random, metrics, &[home.name.as_str()]),
    }
}

/// Dimensions of `home` and of the datasets its relationships reach, 0 to 2 metrics of
/// `home` or of one of those datasets, at least one dimension or metric, and a dimension
/// filter one time in three.
fn semantic_query(
    random: &mut Random,
    home: &Dataset,
    datasets: &[Dataset],
    relationships: &[Relationship],
    metrics: &[Metric],
) -> Query {
    let mut reached: Vec<&str> = vec![home.name.as_str()];
    reached.extend(
        relationships
            .iter()
            .filter(|edge| edge.from == home.name)
            .map(|edge| edge.to.as_str()),
    );
    let candidates: Vec<(String, &Field)> = datasets
        .iter()
        .filter(|dataset| reached.contains(&dataset.name.as_str()))
        .flat_map(|dataset| {
            data_fields(dataset)
                .into_iter()
                .map(|field| (format!("{}.{}", dataset.name, field.name), field))
        })
        .collect();
    let names: Vec<String> = candidates.iter().map(|(name, _)| name.clone()).collect();
    let mut dimensions = random.subset(&names);
    dimensions.truncate(2);
    let mut chosen = if random.chance(1, 5) {
        Vec::new()
    } else {
        some_metrics(random, metrics, &reached)
    };
    if dimensions.is_empty() && chosen.is_empty() {
        chosen = some_metrics(random, metrics, &[home.name.as_str()]);
    }
    let filter = match random.pick(&candidates) {
        Some((dimension, field)) if random.chance(1, 3) => Some(DimensionFilter {
            dimension: dimension.clone(),
            operator: OPERATORS[random.below(OPERATORS.len())],
            literal: value(random, field.kind),
        }),
        _ => None,
    };
    Query::Semantic {
        dimensions,
        metrics: chosen,
        filter,
    }
}

/// 1 or 2 distinct metrics whose home is one of `homes`; the first from the first home.
fn some_metrics(random: &mut Random, metrics: &[Metric], homes: &[&str]) -> Vec<String> {
    let own: Vec<&Metric> = metrics
        .iter()
        .filter(|metric| homes.first() == Some(&metric.dataset.as_str()))
        .collect();
    let others: Vec<&Metric> = metrics
        .iter()
        .filter(|metric| homes.contains(&metric.dataset.as_str()))
        .collect();
    let mut chosen: Vec<String> = random
        .pick(&own)
        .map(|metric| metric.name.clone())
        .into_iter()
        .collect();
    if random.chance(1, 3)
        && let Some(metric) = random.pick(&others)
        && !chosen.contains(&metric.name)
    {
        chosen.push(metric.name.clone());
    }
    chosen
}

/// The data fields of `dataset`, without its key and foreign keys.
fn data_fields(dataset: &Dataset) -> Vec<&Field> {
    dataset
        .fields
        .iter()
        .filter(|field| field.name.starts_with('f'))
        .collect()
}

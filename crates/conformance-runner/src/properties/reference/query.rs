//! The reference evaluation of the query of an input set (CS-4.7): the independent oracle of
//! the generated differential test. It reads only the generated input set and uses no code of
//! the compiler's crates.
//!
//! The rows a query reads are those of V(D) of its dataset, computed by the reference
//! evaluation of T6, so the row policies need no evaluation of their own here. The oracle
//! evaluates the queries whose result standard SQL defines without any rule of the model: a
//! query of the SQL form, which groups one dataset by its fields, and a semantic query whose
//! dimensions, metrics and filter all belong to one dataset. Each output row is a group of the
//! filtered rows with equal dimension values, NULL values equal; each metric is its aggregate
//! over the group: `SUM` of the non-NULL values or NULL without any, `COUNT` of the non-NULL
//! values, and `MIN` and `MAX` of the non-NULL values or NULL without any. Every other query is
//! declined, with the reason, and never compared.

use std::collections::BTreeMap;

use crate::properties::input::{Dataset, DimensionFilter, InputSet, Metric, Query, Value};
use crate::properties::reference::{Truth, compare, reduced_input_set};

/// What the oracle returns for an input set.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Evaluated {
    /// The rows of the query, in no particular order: the dimension values in query order,
    /// then the metric values in query order.
    Rows(Vec<Vec<Value>>),
    /// The oracle does not evaluate this query, for the reason given.
    Declined(&'static str),
}

/// A query of one dataset, as the oracle evaluates it.
struct Grouping<'input> {
    dataset: &'input Dataset,
    keys: Vec<usize>,
    metrics: Vec<(&'input str, usize)>,
    filter: Option<&'input DimensionFilter>,
}

/// The rows the query of `input` returns over the visible rows of its dataset.
#[must_use]
pub fn evaluate_query(input: &InputSet) -> Evaluated {
    let reduced = reduced_input_set(input);
    let grouping = match grouping_of(&reduced) {
        Ok(grouping) => grouping,
        Err(reason) => return Evaluated::Declined(reason),
    };
    let rows = filtered_rows(&grouping);
    if grouping.keys.is_empty() && rows.is_empty() {
        return Evaluated::Declined("a query without dimensions over no row");
    }
    let mut groups: BTreeMap<Vec<Value>, Vec<&Vec<Value>>> = BTreeMap::new();
    for row in rows {
        let key = grouping
            .keys
            .iter()
            .map(|index| row[*index].clone())
            .collect();
        groups.entry(key).or_default().push(row);
    }
    let mut result = Vec::with_capacity(groups.len());
    for (mut key, members) in groups {
        for (function, index) in &grouping.metrics {
            match aggregate(function, *index, &members) {
                Some(value) => key.push(value),
                None => return Evaluated::Declined("an aggregate the oracle does not evaluate"),
            }
        }
        result.push(key);
    }
    Evaluated::Rows(result)
}

/// The dataset, the grouping fields, the metrics and the filter of the query of `input`, or
/// why the oracle declines it.
fn grouping_of(input: &InputSet) -> Result<Grouping<'_>, &'static str> {
    match &input.query {
        Query::Sql {
            dataset,
            group_by,
            metrics,
        } => {
            let dataset = input.dataset(dataset).ok_or("an unknown dataset")?;
            let keys = field_indexes(dataset, group_by.iter().map(String::as_str))?;
            let metrics = metric_columns(input, dataset, metrics)?;
            Ok(Grouping {
                dataset,
                keys,
                metrics,
                filter: None,
            })
        }
        Query::Semantic {
            dimensions,
            metrics,
            filter,
        } => semantic_grouping(input, dimensions, metrics, filter.as_ref()),
    }
}

/// The grouping of a semantic query whose dimensions, metrics and filter belong to one
/// dataset.
fn semantic_grouping<'input>(
    input: &'input InputSet,
    dimensions: &'input [String],
    metrics: &'input [String],
    filter: Option<&'input DimensionFilter>,
) -> Result<Grouping<'input>, &'static str> {
    let mut datasets: Vec<&str> = dimensions.iter().map(|name| dataset_part(name)).collect();
    datasets.extend(filter.map(|filter| dataset_part(&filter.dimension)));
    for name in metrics {
        let metric = metric_named(input, name)?;
        datasets.push(&metric.dataset);
    }
    let home = *datasets
        .first()
        .ok_or("a query without dimensions or metrics")?;
    if datasets.iter().any(|name| *name != home) {
        return Err("a query that reads several datasets");
    }
    let dataset = input.dataset(home).ok_or("an unknown dataset")?;
    let keys = field_indexes(dataset, dimensions.iter().map(|name| field_part(name)))?;
    Ok(Grouping {
        dataset,
        keys,
        metrics: metric_columns(input, dataset, metrics)?,
        filter,
    })
}

/// The rows of the dataset of `grouping` that its filter keeps: those for which it is TRUE.
fn filtered_rows<'input>(grouping: &Grouping<'input>) -> Vec<&'input Vec<Value>> {
    let index = grouping
        .filter
        .and_then(|filter| grouping.dataset.field_index(field_part(&filter.dimension)));
    grouping
        .dataset
        .rows
        .iter()
        .filter(|row| match (grouping.filter, index) {
            (Some(filter), Some(index)) => {
                compare(&row[index], filter.operator, &filter.literal) == Truth::True
            }
            _ => true,
        })
        .collect()
}

/// The aggregate `function` of the column `index` over `rows`; `None` for a function the
/// oracle does not evaluate or a sum outside the integers it holds.
fn aggregate(function: &str, index: usize, rows: &[&Vec<Value>]) -> Option<Value> {
    let values = rows
        .iter()
        .map(|row| &row[index])
        .filter(|value| **value != Value::Null);
    match function {
        "COUNT" => i64::try_from(values.count()).ok().map(Value::Integer),
        "MIN" => Some(values.min().cloned().unwrap_or(Value::Null)),
        "MAX" => Some(values.max().cloned().unwrap_or(Value::Null)),
        "SUM" => sum(values),
        _ => None,
    }
}

/// The sum of `values`, all integers or all decimals; NULL without any.
fn sum<'value>(values: impl Iterator<Item = &'value Value>) -> Option<Value> {
    let mut total: Option<Value> = None;
    for value in values {
        total = Some(match (total, value) {
            (None, Value::Integer(number)) => Value::Integer(*number),
            (None, Value::Decimal(number)) => Value::Decimal(*number),
            (Some(Value::Integer(sum)), Value::Integer(number)) => {
                Value::Integer(sum.checked_add(*number)?)
            }
            (Some(Value::Decimal(sum)), Value::Decimal(number)) => {
                Value::Decimal(sum.checked_add(*number)?)
            }
            _ => return None,
        });
    }
    Some(total.unwrap_or(Value::Null))
}

/// The indexes of the fields `names` of `dataset`, in order.
fn field_indexes<'name>(
    dataset: &Dataset,
    names: impl Iterator<Item = &'name str>,
) -> Result<Vec<usize>, &'static str> {
    names
        .map(|name| dataset.field_index(name).ok_or("an unknown field"))
        .collect()
}

/// The function and the column index of each metric of `names`, all of `dataset`.
fn metric_columns<'input>(
    input: &'input InputSet,
    dataset: &Dataset,
    names: &[String],
) -> Result<Vec<(&'input str, usize)>, &'static str> {
    names
        .iter()
        .map(|name| {
            let metric = metric_named(input, name)?;
            if metric.dataset != dataset.name {
                return Err("a metric of another dataset");
            }
            let index = dataset
                .field_index(&metric.field)
                .ok_or("an unknown field")?;
            Ok((metric.function.as_str(), index))
        })
        .collect()
}

/// The metric named `name`.
fn metric_named<'input>(
    input: &'input InputSet,
    name: &str,
) -> Result<&'input Metric, &'static str> {
    input
        .metrics
        .iter()
        .find(|metric| metric.name == name)
        .ok_or("an unknown metric")
}

/// The dataset of the dimension `dataset.field`.
fn dataset_part(dimension: &str) -> &str {
    dimension
        .split_once('.')
        .map_or(dimension, |(dataset, _)| dataset)
}

/// The field of the dimension `dataset.field`.
fn field_part(dimension: &str) -> &str {
    dimension
        .split_once('.')
        .map_or(dimension, |(_, field)| field)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::properties::generate;

    #[test]
    fn cs_4_7_the_oracle_evaluates_some_generated_queries_and_declines_others() {
        let (mut evaluated, mut declined) = (0, 0);
        for index in 0..64 {
            match evaluate_query(&generate(1, index)) {
                Evaluated::Rows(_) => evaluated += 1,
                Evaluated::Declined(_) => declined += 1,
            }
        }
        assert!(
            evaluated >= 16,
            "{evaluated} evaluated, {declined} declined"
        );
        assert!(declined >= 1, "{evaluated} evaluated, {declined} declined");
    }

    #[test]
    fn cs_4_7_sums_and_counts_ignore_nulls() {
        let rows = [
            vec![Value::Integer(2)],
            vec![Value::Null],
            vec![Value::Integer(3)],
        ];
        let rows: Vec<&Vec<Value>> = rows.iter().collect();
        assert_eq!(aggregate("SUM", 0, &rows), Some(Value::Integer(5)));
        assert_eq!(aggregate("COUNT", 0, &rows), Some(Value::Integer(2)));
        assert_eq!(aggregate("MIN", 0, &rows), Some(Value::Integer(2)));
        assert_eq!(aggregate("MAX", 0, &rows[1..2]), Some(Value::Null));
        assert_eq!(aggregate("SUM", 0, &rows[1..2]), Some(Value::Null));
    }
}

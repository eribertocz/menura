//! Values of generated rows and literals: small domains, so that conditions, keys and filters
//! often match.

use crate::properties::input::{Dataset, FieldKind, Relationship, Value};
use crate::properties::random::Random;

/// The texts a text field, literal or attribute takes.
const TEXTS: [&str; 3] = ["a", "b", "c"];

/// A value of `kind`, never NULL.
pub(super) fn value(random: &mut Random, kind: FieldKind) -> Value {
    match kind {
        FieldKind::Integer => Value::Integer(i64::try_from(random.below(5)).unwrap_or(0)),
        FieldKind::Decimal => Value::Decimal(i64::try_from(random.below(9) * 25).unwrap_or(0)),
        FieldKind::Text => Value::Text(TEXTS[random.below(TEXTS.len())].to_owned()),
        FieldKind::Date => Value::Date(u16::try_from(random.between(1, 5)).unwrap_or(1)),
    }
}

/// Fills every dataset with 0 to 6 rows: `id` from 1, foreign keys that are NULL, refer to a
/// row, or refer to no row, and data values that are NULL one time in five when nullable.
pub(super) fn fill_rows(
    random: &mut Random,
    datasets: &mut [Dataset],
    relationships: &[Relationship],
) {
    let counts: Vec<(String, usize)> = datasets
        .iter()
        .map(|dataset| (dataset.name.clone(), random.between(0, 6)))
        .collect();
    for (dataset, (_, count)) in datasets.iter_mut().zip(&counts) {
        for id in 1..=*count {
            let row = dataset
                .fields
                .iter()
                .map(|field| {
                    if field.name == "id" {
                        return Value::Integer(i64::try_from(id).unwrap_or(0));
                    }
                    if let Some(edge) = relationships
                        .iter()
                        .find(|edge| edge.from == dataset.name && edge.from_field == field.name)
                    {
                        return foreign_key(random, target_count(&counts, &edge.to));
                    }
                    if field.nullable && random.chance(1, 5) {
                        Value::Null
                    } else {
                        value(random, field.kind)
                    }
                })
                .collect();
            dataset.rows.push(row);
        }
    }
}

fn target_count(counts: &[(String, usize)], name: &str) -> usize {
    counts
        .iter()
        .find(|(dataset, _)| dataset == name)
        .map_or(0, |(_, count)| *count)
}

/// A foreign key: NULL one time in five, otherwise an `id` from 1 to one past the last row.
fn foreign_key(random: &mut Random, target_rows: usize) -> Value {
    if random.chance(1, 5) {
        return Value::Null;
    }
    Value::Integer(i64::try_from(random.between(1, target_rows + 1)).unwrap_or(0))
}

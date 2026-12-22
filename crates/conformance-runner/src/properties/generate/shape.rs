//! The shape of a generated model: datasets and their fields, relationships and metrics.

use crate::properties::input::{Dataset, Field, FieldKind, Metric, Relationship};
use crate::properties::random::Random;

/// The kinds of data fields (T9).
const KINDS: [FieldKind; 4] = [
    FieldKind::Integer,
    FieldKind::Decimal,
    FieldKind::Text,
    FieldKind::Date,
];

/// 1 to 6 datasets `d0`, `d1`, …, each with its key `id` and 1 to 3 data fields `f1`, … of
/// random kinds, nullable four times in five.
pub(super) fn datasets(random: &mut Random) -> Vec<Dataset> {
    (0..random.between(1, 6))
        .map(|index| {
            let mut fields = vec![Field {
                name: "id".to_owned(),
                kind: FieldKind::Integer,
                nullable: false,
            }];
            for number in 1..=random.between(1, 3) {
                fields.push(Field {
                    name: format!("f{number}"),
                    kind: KINDS[random.below(KINDS.len())],
                    nullable: !random.chance(1, 5),
                });
            }
            Dataset {
                name: format!("d{index}"),
                fields,
                rows: Vec::new(),
                policies: Vec::new(),
            }
        })
        .collect()
}

/// 0 to 6 many-to-one relationships between two different datasets, each from a new nullable
/// foreign-key field `k<n>` to the `id` of its target. One time in four a relationship repeats
/// the two datasets of an earlier one, so that several relationships join the same pair; the
/// random ends give chains, diamonds and cycles.
pub(super) fn relationships(random: &mut Random, datasets: &mut [Dataset]) -> Vec<Relationship> {
    let mut found: Vec<Relationship> = Vec::new();
    if datasets.len() < 2 {
        return found;
    }
    for number in 1..=random.between(0, 6) {
        let (from, to) = match random.pick(&found) {
            Some(earlier) if random.chance(1, 4) => (earlier.from.clone(), earlier.to.clone()),
            _ => {
                let from = random.below(datasets.len());
                let offset = random.between(1, datasets.len() - 1);
                let to = (from + offset) % datasets.len();
                (datasets[from].name.clone(), datasets[to].name.clone())
            }
        };
        let from_field = format!("k{number}");
        if let Some(dataset) = datasets.iter_mut().find(|dataset| dataset.name == from) {
            dataset.fields.push(Field {
                name: from_field.clone(),
                kind: FieldKind::Integer,
                nullable: true,
            });
        }
        found.push(Relationship {
            name: format!("r{number}"),
            from,
            from_field,
            to,
        });
    }
    found
}

/// 1 or 2 metrics per dataset, `m1`, `m2`, …: `SUM` of a numeric field, `COUNT` of any field,
/// `MIN` or `MAX` of a data field.
pub(super) fn metrics(random: &mut Random, datasets: &[Dataset]) -> Vec<Metric> {
    let mut found = Vec::new();
    for dataset in datasets {
        for _ in 0..random.between(1, 2) {
            let data: Vec<&Field> = dataset
                .fields
                .iter()
                .filter(|field| field.name.starts_with('f'))
                .collect();
            let numeric: Vec<&Field> = data
                .iter()
                .copied()
                .filter(|field| matches!(field.kind, FieldKind::Integer | FieldKind::Decimal))
                .collect();
            let (function, field) = match random.below(4) {
                0 if !numeric.is_empty() => ("SUM", random.pick(&numeric).copied()),
                2 => ("MIN", random.pick(&data).copied()),
                3 => ("MAX", random.pick(&data).copied()),
                _ => ("COUNT", random.pick(&dataset.fields)),
            };
            let field = field.map_or_else(|| "id".to_owned(), |field| field.name.clone());
            found.push(Metric {
                name: format!("m{}", found.len() + 1),
                function: function.to_owned(),
                dataset: dataset.name.clone(),
                field,
            });
        }
    }
    found
}

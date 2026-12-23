//! The generator of T9: from a seed and an input-set index, one input set covering 1 to 6
//! datasets with integer, decimal, text and date fields holding NULLs; single-column
//! many-to-one relationships in chains, diamonds and cycles, several of them between the same
//! two datasets; row policies with and without `roles` and `exempt_roles`, comparing a field
//! with a literal or with a scalar, list or empty-list attribute; queries of both forms; and a
//! security context with any subset of the roles and every attribute the policies name.

mod context;
mod policies;
mod query;
mod shape;
mod values;

use crate::properties::input::InputSet;
use crate::properties::random::Random;

/// The input set `index` of `seed`. The same seed and index give the same input set on every
/// platform and toolchain.
#[must_use]
pub fn generate(seed: u64, index: u64) -> InputSet {
    let mut random = Random::for_input_set(seed, index);
    let roles: Vec<String> = (1..=random.between(1, 3))
        .map(|n| format!("r{n}"))
        .collect();
    let mut datasets = shape::datasets(&mut random);
    let relationships = shape::relationships(&mut random, &mut datasets);
    values::fill_rows(&mut random, &mut datasets, &relationships);
    let attributes = policies::add_policies(&mut random, &mut datasets, &roles);
    let metrics = shape::metrics(&mut random, &datasets);
    let context = context::security_context(&mut random, &roles, &attributes);
    let query = query::query(&mut random, &datasets, &relationships, &metrics);
    InputSet {
        datasets,
        relationships,
        metrics,
        roles,
        attributes,
        context,
        query,
    }
}

#[cfg(test)]
mod tests {
    use sha2::{Digest, Sha256};

    use super::*;
    use crate::properties::input::{Condition, FieldKind, Policy, Query, Value};
    use crate::properties::render::render;

    /// The SHA-256 of the documents of the 256 input sets of seed `1`, each file preceded by
    /// its name and both followed by a NUL byte. It changes only when the generator does; the
    /// same value on Linux, macOS and Windows proves T9's platform independence.
    const SEED_1_DIGEST: &str = "0bd096f06732913e3bfaf938f882a6b8ce028f117581c3f4dec3ae6bfbf7752d";

    #[test]
    fn t9_seed_1_yields_the_stored_documents() {
        let mut hasher = Sha256::new();
        for index in 0..256 {
            for (name, text) in render(&generate(1, index)).files() {
                hasher.update(name.as_bytes());
                hasher.update([0]);
                hasher.update(text.as_bytes());
                hasher.update([0]);
            }
        }
        let digest = crate::fuzz_seeds::hex(&hasher.finalize());
        assert_eq!(digest, SEED_1_DIGEST);
    }

    #[test]
    fn t9_the_same_seed_and_index_give_the_same_input_set() {
        assert_eq!(generate(7, 3), generate(7, 3));
        assert_ne!(generate(7, 3), generate(7, 4));
    }

    #[test]
    fn t9_seed_1_covers_the_shapes_and_data_of_the_generator() {
        let inputs = seed_1_input_sets();
        let any = |test: &dyn Fn(&InputSet) -> bool| inputs.iter().any(test);
        assert!(any(&|input| input.datasets.len() == 1));
        assert!(any(&|input| input.datasets.len() == 6));
        assert!(any(&|input| has_cycle(input)));
        assert!(any(&|input| has_chain(input)));
        assert!(any(&|input| has_diamond(input)));
        assert!(any(&|input| repeats_a_pair(input)));
        for function in ["SUM", "COUNT", "MIN", "MAX"] {
            assert!(
                any(&|input| input
                    .metrics
                    .iter()
                    .any(|metric| metric.function == function)),
                "{function}"
            );
        }
        for kind in [
            FieldKind::Integer,
            FieldKind::Decimal,
            FieldKind::Text,
            FieldKind::Date,
        ] {
            assert!(any(&|input| holds_null(input, kind)), "{kind:?}");
        }
    }

    #[test]
    fn t9_seed_1_covers_the_policies_and_queries_of_the_generator() {
        let inputs = seed_1_input_sets();
        let any = |test: &dyn Fn(&InputSet) -> bool| inputs.iter().any(test);
        assert!(any(&|input| {
            policies(input)
                .iter()
                .any(|policy| matches!(policy.condition, Condition::Literal { .. }))
        }));
        assert!(any(&|input| {
            policies(input)
                .iter()
                .any(|policy| matches!(policy.condition, Condition::InList { .. }))
        }));
        assert!(any(&|input| policies(input)
            .iter()
            .any(|policy| policy.roles.is_empty())));
        assert!(any(&|input| policies(input)
            .iter()
            .any(|policy| !policy.roles.is_empty())));
        assert!(any(&|input| {
            policies(input)
                .iter()
                .any(|policy| !policy.exempt_roles.is_empty())
        }));
        assert!(any(&|input| {
            policies(input)
                .iter()
                .any(|policy| matches!(policy.condition, Condition::Attribute { .. }))
        }));
        assert!(any(&|input| {
            input.context.attributes.iter().any(|(_, value)| {
                *value == crate::properties::input::AttributeValue::List(Vec::new())
            })
        }));
        assert!(any(&|input| matches!(input.query, Query::Sql { .. })));
        assert!(any(&|input| {
            matches!(
                &input.query,
                Query::Semantic {
                    filter: Some(_),
                    ..
                }
            )
        }));
        assert!(any(&|input| input.context.roles.is_empty()));
    }

    /// The 256 input sets of seed 1.
    fn seed_1_input_sets() -> Vec<InputSet> {
        (0..256).map(|index| generate(1, index)).collect()
    }

    /// Every policy of every dataset of `input`.
    fn policies(input: &InputSet) -> Vec<Policy> {
        input
            .datasets
            .iter()
            .flat_map(|dataset| dataset.policies.clone())
            .collect()
    }

    /// Whether a data field of `kind` holds NULL in some row.
    fn holds_null(input: &InputSet, kind: FieldKind) -> bool {
        input.datasets.iter().any(|dataset| {
            dataset.fields.iter().enumerate().any(|(index, field)| {
                field.kind == kind
                    && field.name.starts_with('f')
                    && dataset.rows.iter().any(|row| row[index] == Value::Null)
            })
        })
    }

    /// The datasets reachable from `start` along one or more relationships.
    fn reachable<'input>(input: &'input InputSet, start: &str) -> Vec<&'input str> {
        let mut reached: Vec<&str> = Vec::new();
        let mut pending = vec![start];
        while let Some(current) = pending.pop() {
            for edge in input
                .relationships
                .iter()
                .filter(|edge| edge.from == current)
            {
                if !reached.contains(&edge.to.as_str()) {
                    reached.push(&edge.to);
                    pending.push(&edge.to);
                }
            }
        }
        reached
    }

    /// Whether relationships `a -> b -> c` join three different datasets.
    fn has_chain(input: &InputSet) -> bool {
        input.relationships.iter().any(|first| {
            input.relationships.iter().any(|second| {
                second.from == first.to && second.to != first.from && first.from != first.to
            })
        })
    }

    /// Whether two relationships leave one dataset for two different datasets from which a
    /// third dataset is reached.
    fn has_diamond(input: &InputSet) -> bool {
        input.relationships.iter().any(|left| {
            input.relationships.iter().any(|right| {
                left.from == right.from
                    && left.to != right.to
                    && reachable(input, &left.to).iter().any(|target| {
                        *target != left.from
                            && *target != right.to
                            && reachable(input, &right.to).contains(target)
                    })
            })
        })
    }

    fn repeats_a_pair(input: &InputSet) -> bool {
        input.relationships.iter().enumerate().any(|(index, edge)| {
            input.relationships[..index]
                .iter()
                .any(|earlier| earlier.from == edge.from && earlier.to == edge.to)
        })
    }

    /// Whether the relationships, as directed edges, have a cycle.
    fn has_cycle(input: &InputSet) -> bool {
        input.datasets.iter().any(|start| {
            let mut reached = vec![start.name.as_str()];
            let mut position = 0;
            while let Some(current) = reached.get(position).copied() {
                position += 1;
                for edge in input
                    .relationships
                    .iter()
                    .filter(|edge| edge.from == current)
                {
                    if edge.to == start.name {
                        return true;
                    }
                    if !reached.contains(&edge.to.as_str()) {
                        reached.push(&edge.to);
                    }
                }
            }
            false
        })
    }
}

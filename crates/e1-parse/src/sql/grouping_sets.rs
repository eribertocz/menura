//! The grouping sets of `GROUP BY` (SQG-2.2, SQG-2.3): the sets each element stands for, and
//! their cross product in text order.

use menura_representations::grouping::GroupingSet;

/// A key of an element resolved to the item it lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct KeyedEntry {
    /// The position of the item, from 0.
    pub(super) position: usize,
    /// The key as written.
    pub(super) written: String,
}

/// The sets one element stands for (SQG-2.2), its keys resolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum ElementSets {
    /// `GROUPING SETS (…)` as written, a key, `( )` or the keys of `GROUP BY ALL`: these sets.
    Listed(Vec<Vec<KeyedEntry>>),
    /// `ROLLUP (k1, …, kn)`.
    Rollup(Vec<KeyedEntry>),
    /// `CUBE (k1, …, kn)`.
    Cube(Vec<KeyedEntry>),
}

impl ElementSets {
    /// The one set `keys`.
    pub(super) fn one(keys: Vec<KeyedEntry>) -> Self {
        Self::Listed(vec![keys])
    }

    /// Every key the element writes.
    pub(super) fn keys(&self) -> Vec<&KeyedEntry> {
        match self {
            Self::Listed(sets) => sets.iter().flatten().collect(),
            Self::Rollup(keys) | Self::Cube(keys) => keys.iter().collect(),
        }
    }

    /// The number of sets it stands for, at most `u128::MAX`.
    fn count(&self) -> u128 {
        match self {
            Self::Listed(sets) => sets.len() as u128,
            Self::Rollup(keys) => (keys.len() as u128).saturating_add(1),
            Self::Cube(keys) => u32::try_from(keys.len())
                .ok()
                .and_then(|length| 1_u128.checked_shl(length))
                .unwrap_or(u128::MAX),
        }
    }

    /// Its sets, in order (SQG-2.2).
    fn sets(&self) -> Vec<Vec<&KeyedEntry>> {
        match self {
            Self::Listed(sets) => sets.iter().map(|set| set.iter().collect()).collect(),
            Self::Rollup(keys) => (0..=keys.len())
                .rev()
                .map(|length| keys.iter().take(length).collect())
                .collect(),
            Self::Cube(keys) => {
                let length = keys.len();
                (0..1_usize << length)
                    .map(|subset| {
                        keys.iter()
                            .zip((0..length).rev())
                            .filter(|(_, bit)| (subset >> bit) & 1 == 0)
                            .map(|(key, _)| key)
                            .collect()
                    })
                    .collect()
            }
        }
    }
}

/// The number of grouping sets of `elements`, the product of their counts, at most
/// `u128::MAX` (SQG-2.4).
pub(super) fn count(elements: &[ElementSets]) -> u128 {
    elements.iter().fold(1_u128, |product, element| {
        product.saturating_mul(element.count())
    })
}

/// The grouping sets of `elements`, in text order, the first element varying slowest
/// (SQG-2.3); the one empty set without element. Call only when [`count`] is within the bound
/// of SQG-2.4.
pub(super) fn grouping_sets(elements: &[ElementSets]) -> Vec<GroupingSet> {
    let mut combinations: Vec<Vec<&KeyedEntry>> = vec![Vec::new()];
    for element in elements {
        let sets = element.sets();
        combinations = combinations
            .iter()
            .flat_map(|prefix| {
                sets.iter().map(move |set| {
                    let mut combined = prefix.clone();
                    combined.extend(set.iter().copied());
                    combined
                })
            })
            .collect();
    }
    combinations.into_iter().map(grouping_set).collect()
}

/// The grouping set of the keys `keys`, each item once, written as the query writes them.
fn grouping_set(keys: Vec<&KeyedEntry>) -> GroupingSet {
    let mut written: Vec<&str> = Vec::new();
    let mut positions: Vec<usize> = Vec::new();
    for key in keys {
        if !positions.contains(&key.position) {
            positions.push(key.position);
            written.push(&key.written);
        }
    }
    GroupingSet::new(positions, format!("({})", written.join(", ")))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn keys(names: &[&str]) -> Vec<KeyedEntry> {
        names
            .iter()
            .enumerate()
            .map(|(position, name)| KeyedEntry {
                position,
                written: (*name).to_owned(),
            })
            .collect()
    }

    fn written(sets: &[GroupingSet]) -> Vec<&str> {
        sets.iter().map(GroupingSet::written).collect()
    }

    #[test]
    fn sqg_2_2_rollup_and_cube_order() {
        let rollup = grouping_sets(&[ElementSets::Rollup(keys(&["a", "b"]))]);
        assert_eq!(written(&rollup), ["(a, b)", "(a)", "()"]);
        let cube = grouping_sets(&[ElementSets::Cube(keys(&["a", "b"]))]);
        assert_eq!(written(&cube), ["(a, b)", "(a)", "(b)", "()"]);
    }

    #[test]
    fn sqg_2_3_cross_product_in_text_order() {
        let a = ElementSets::one(keys(&["a"]));
        let mut rest = keys(&["x", "b", "c"]);
        rest.remove(0);
        let rollup = ElementSets::Rollup(rest);
        let sets = grouping_sets(&[a, rollup]);
        assert_eq!(written(&sets), ["(a, b, c)", "(a, b)", "(a)"]);
    }

    #[test]
    fn sqg_2_4_counts_saturate() {
        let cube = ElementSets::Cube(keys(&["a"; 200]));
        assert_eq!(count(&[cube]), u128::MAX);
        assert_eq!(count(&[ElementSets::Cube(keys(&["a"; 6]))]), 64);
    }
}

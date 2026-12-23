//! The visible rows V(D) of every dataset (E4-6.5 to E4-6.6), and the reduced input set of T6
//! that holds only them.

use std::collections::{BTreeMap, BTreeSet};

use crate::properties::input::{InputSet, Relationship, Value};
use crate::properties::reference::policies::row_passes;

/// The visible rows of `dataset` for the security context of `input`, as row positions in
/// order, or an empty list for an unknown dataset (E4-6.5).
#[must_use]
pub fn visible_rows(input: &InputSet, dataset: &str) -> Vec<usize> {
    let evaluation = Evaluation::new(input);
    let mut memo = BTreeMap::new();
    evaluation.visible(dataset, &[dataset.to_owned()], &mut memo)
}

/// `input` with, for every dataset, only the rows of V(D): the reduced database of T6.
#[must_use]
pub fn reduced_input_set(input: &InputSet) -> InputSet {
    let mut reduced = input.clone();
    for dataset in &mut reduced.datasets {
        let kept: BTreeSet<usize> = visible_rows(input, &dataset.name).into_iter().collect();
        dataset.rows = dataset
            .rows
            .iter()
            .enumerate()
            .filter(|(position, _)| kept.contains(position))
            .map(|(_, row)| row.clone())
            .collect();
    }
    reduced
}

/// The input set with the datasets that have row policies or reach one (E4-6.5).
struct Evaluation<'input> {
    input: &'input InputSet,
    governed: BTreeSet<&'input str>,
}

/// The visible rows already computed, by dataset and current chain.
type Memo = BTreeMap<(String, Vec<String>), Vec<usize>>;

impl<'input> Evaluation<'input> {
    fn new(input: &'input InputSet) -> Self {
        let mut governed: BTreeSet<&str> = input
            .datasets
            .iter()
            .filter(|dataset| !dataset.policies.is_empty())
            .map(|dataset| dataset.name.as_str())
            .collect();
        loop {
            let reaching: Vec<&str> = input
                .relationships
                .iter()
                .filter(|edge| governed.contains(edge.to.as_str()))
                .map(|edge| edge.from.as_str())
                .filter(|from| !governed.contains(from))
                .collect();
            if reaching.is_empty() {
                break;
            }
            governed.extend(reaching);
        }
        Self { input, governed }
    }

    /// V(`dataset`) while `chain`, which ends with `dataset`, is the current chain of
    /// relationships (E4-6.5b).
    fn visible(&self, dataset: &str, chain: &[String], memo: &mut Memo) -> Vec<usize> {
        let mut sorted_chain = chain.to_vec();
        sorted_chain.sort();
        let key = (dataset.to_owned(), sorted_chain);
        if let Some(found) = memo.get(&key) {
            return found.clone();
        }
        let Some(data) = self.input.dataset(dataset) else {
            return Vec::new();
        };
        let followed: Vec<&Relationship> = self
            .input
            .relationships
            .iter()
            .filter(|edge| edge.from == dataset)
            .filter(|edge| !chain.contains(&edge.to) && self.governed.contains(edge.to.as_str()))
            .collect();
        let related: Vec<(Option<usize>, BTreeSet<Value>, BTreeSet<Value>)> = followed
            .iter()
            .map(|edge| self.related_keys(edge, chain, memo))
            .collect();
        let visible: Vec<usize> = data
            .rows
            .iter()
            .enumerate()
            .filter(|(_, row)| row_passes(data, row, &self.input.context))
            .filter(|(_, row)| {
                related.iter().all(|(position, all, kept)| {
                    let key = position.and_then(|index| row.get(index));
                    key.is_some_and(|key| {
                        *key != Value::Null && all.contains(key) && kept.contains(key)
                    })
                })
            })
            .map(|(position, _)| position)
            .collect();
        memo.insert(key, visible.clone());
        visible
    }

    /// For one followed relationship: the position of its foreign key, the keys of every row of
    /// the related dataset, and the keys of which every related row is visible (E4-6.5a).
    fn related_keys(
        &self,
        edge: &Relationship,
        chain: &[String],
        memo: &mut Memo,
    ) -> (Option<usize>, BTreeSet<Value>, BTreeSet<Value>) {
        let position = self
            .input
            .dataset(&edge.from)
            .and_then(|from| from.field_index(&edge.from_field));
        let Some(target) = self.input.dataset(&edge.to) else {
            return (position, BTreeSet::new(), BTreeSet::new());
        };
        let mut next_chain = chain.to_vec();
        next_chain.push(edge.to.clone());
        let visible: BTreeSet<usize> = self
            .visible(&edge.to, &next_chain, memo)
            .into_iter()
            .collect();
        let key_of = |row: &Vec<Value>| row.first().cloned().unwrap_or(Value::Null);
        let all: BTreeSet<Value> = target.rows.iter().map(key_of).collect();
        let hidden: BTreeSet<Value> = target
            .rows
            .iter()
            .enumerate()
            .filter(|(index, _)| !visible.contains(index))
            .map(|(_, row)| key_of(row))
            .collect();
        let kept = all.difference(&hidden).cloned().collect();
        (position, all, kept)
    }
}

#[cfg(test)]
#[path = "visibility_tests.rs"]
mod tests;

//! Reachability and the number of paths in a graph without a cycle (E0E-2.4, E0E-4, E0E-6),
//! by sets of datasets.
//!
//! Without a cycle, no walk repeats a dataset, so every walk is a path, and the paths from `v`
//! to `t` are the edges `v → s` each followed by the paths from `s` to `t`, with one path from
//! `t` to itself. Taking the successors of `v` one edge at a time, `t` has more than one path
//! from `v` when it has more than one from one successor, or one from two edges. In reverse
//! topological order each dataset reads only sets already built, so the graph costs
//! O(E × V / 64) word operations, plus the size of the result.

/// A set of graph datasets, by position, as one bit per dataset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct DatasetBits(Vec<u64>);

impl DatasetBits {
    fn empty(size: usize) -> Self {
        Self(vec![0; size.div_ceil(64)])
    }

    fn insert(&mut self, dataset: usize) {
        if let Some(word) = self.0.get_mut(dataset / 64) {
            *word |= 1 << (dataset % 64);
        }
    }

    /// Whether `dataset` is in the set.
    pub(super) fn contains(&self, dataset: usize) -> bool {
        self.0
            .get(dataset / 64)
            .is_some_and(|word| word & (1 << (dataset % 64)) != 0)
    }

    /// The datasets of the set, in increasing position.
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "each member rebuilt from its word index and bit is a dataset position that was \
                  inserted as a usize"
    )]
    pub(super) fn members(&self) -> impl Iterator<Item = usize> + '_ {
        self.0.iter().enumerate().flat_map(|(index, word)| {
            (0..64)
                .filter(move |bit| word & (1 << bit) != 0)
                .map(move |bit| index * 64 + bit)
        })
    }

    fn union_with(&mut self, other: &Self) {
        for (word, other) in self.0.iter_mut().zip(&other.0) {
            *word |= other;
        }
    }

    /// Adds the datasets that are in both `left` and `right`.
    fn union_with_both(&mut self, left: &Self, right: &Self) {
        for ((word, left), right) in self.0.iter_mut().zip(&left.0).zip(&right.0) {
            *word |= left & right;
        }
    }
}

/// What one dataset reaches in a graph without a cycle.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct AcyclicReach {
    /// The datasets it reaches, itself excluded.
    pub(super) reached: DatasetBits,
    /// The datasets it reaches by more than one path.
    pub(super) several: DatasetBits,
}

/// What each dataset reaches, by position, in the graph whose edges leave each dataset towards
/// `successors[dataset]`, an edge listed once per relationship; `None` when the graph has a
/// cycle.
pub(super) fn acyclic_reachability(successors: &[Vec<usize>]) -> Option<Vec<AcyclicReach>> {
    let size = successors.len();
    let order = topological_order(successors)?;
    let empty = AcyclicReach {
        reached: DatasetBits::empty(size),
        several: DatasetBits::empty(size),
    };
    let mut reach = vec![empty; size];
    for &dataset in order.iter().rev() {
        let mut once = DatasetBits::empty(size);
        let mut several = DatasetBits::empty(size);
        for &successor in successors.get(dataset).into_iter().flatten() {
            let Some(from_successor) = reach.get(successor) else {
                continue;
            };
            let mut through = from_successor.reached.clone();
            through.insert(successor);
            several.union_with(&from_successor.several);
            several.union_with_both(&once, &through);
            once.union_with(&through);
        }
        if let Some(slot) = reach.get_mut(dataset) {
            *slot = AcyclicReach {
                reached: once,
                several,
            };
        }
    }
    Some(reach)
}

/// The datasets in an order where each edge goes forward (Kahn's algorithm); `None` when the
/// graph has a cycle.
#[expect(
    clippy::arithmetic_side_effects,
    reason = "a count is incremented once per edge into its dataset and decremented at most once \
              per such edge, so it stays from 0 to the edge count; `next` indexes `order`"
)]
fn topological_order(successors: &[Vec<usize>]) -> Option<Vec<usize>> {
    let mut incoming = vec![0_usize; successors.len()];
    for &successor in successors.iter().flatten() {
        if let Some(count) = incoming.get_mut(successor) {
            *count += 1;
        }
    }
    let mut order: Vec<usize> = (0..successors.len())
        .filter(|&dataset| incoming.get(dataset) == Some(&0))
        .collect();
    let mut next = 0;
    while let Some(&dataset) = order.get(next) {
        next += 1;
        for &successor in successors.get(dataset).into_iter().flatten() {
            if let Some(count) = incoming.get_mut(successor) {
                *count -= 1;
                if *count == 0 {
                    order.push(successor);
                }
            }
        }
    }
    (order.len() == successors.len()).then_some(order)
}

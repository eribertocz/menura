//! Relationships and the graph of the usable ones (E0H-2 "Graph", E0H-2.3).

use std::borrow::Cow;

use super::common::{Descriptions, DiagnosticCode, NormalizedName, SourceLocation};
use super::validity::{OpenEnd, ValidToBound};

/// One relationship of the model, usable or not. A development-line `OneToMany` relationship is
/// recorded with its sides and their columns exchanged, so that `from` is always its many side;
/// a `OneToOne` relationship is recorded as written, and the graph has an edge for each
/// direction (OSS-5.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Relationship {
    /// Its name.
    pub name: NormalizedName,
    /// The dataset on the many side.
    pub from: NormalizedName,
    /// The dataset on the one side.
    pub to: NormalizedName,
    /// `from_columns`, in the order written.
    pub from_columns: Vec<NormalizedName>,
    /// `to_columns`, in the order written; paired by position with `from_columns`.
    pub to_columns: Vec<NormalizedName>,
    /// Its `temporal` entry when it is a temporal relationship (VAL-2.1); `None` for a plain
    /// one.
    pub temporal: Option<TemporalJoin>,
    /// Its `description`, `label` and `ai_context`.
    pub descriptions: Descriptions,
    /// The query error codes of a query that names it, ordered by code; empty when it is
    /// usable (E0-4.1, E0-4.2a).
    pub query_errors: Vec<DiagnosticCode>,
    /// Where it is written.
    pub location: SourceLocation,
}

impl Relationship {
    /// This relationship as a step that leaves `from` crosses it: itself when `from` is its
    /// `from` dataset, and otherwise itself with its sides and their columns exchanged, as the
    /// edge of a `OneToOne` relationship from its `to` side reads it (OSS-5.3).
    ///
    /// # Examples
    ///
    /// ```
    /// use menura_model::internal_model::{NormalizedName, Relationship};
    /// # fn check(relationship: &Relationship) {
    /// let reversed = relationship.leaving(&relationship.to);
    /// assert_eq!(reversed.from, relationship.to);
    /// assert_eq!(reversed.from_columns, relationship.to_columns);
    /// # }
    /// ```
    #[must_use]
    pub fn leaving(&self, from: &NormalizedName) -> Cow<'_, Self> {
        if &self.from == from || &self.to != from {
            return Cow::Borrowed(self);
        }
        Cow::Owned(Self {
            from: self.to.clone(),
            to: self.from.clone(),
            from_columns: self.to_columns.clone(),
            to_columns: self.from_columns.clone(),
            ..self.clone()
        })
    }
}

/// The `temporal` entry of a temporal relationship (VAL-2.1): each row of `from` joins the
/// versions of `to` that the population covers at its `from_time` value (VAL-2.8).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TemporalJoin {
    /// The field of `from` that holds the time of each row (VAL-2.2).
    pub from_time: NormalizedName,
    /// The `validity` population of `to` that supplies the versions (VAL-2.3).
    pub population: NormalizedName,
}

/// The fields a temporal relationship compares (VAL-2.3, VAL-2.7): its `from_time` and the
/// range of its population, as [`crate::internal_model::InternalModel::temporal_range`]
/// resolves them.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TemporalRange<'model> {
    /// The field of `from` that holds the time of each row.
    pub from_time: &'model NormalizedName,
    /// The population that supplies the versions.
    pub population: &'model NormalizedName,
    /// The field of `to` of the start of validity.
    pub valid_from: &'model NormalizedName,
    /// The field of `to` of the end of validity.
    pub valid_to: &'model NormalizedName,
    /// Whether `valid_to` is the last value covered or the first one not covered (VAL-1.1).
    pub valid_to_bound: ValidToBound,
    /// The `valid_to` value that reads like NULL, when declared (VAL-1.2).
    pub open_end: Option<&'model OpenEnd>,
}

/// The directed graph of the usable relationships, with what each dataset reaches (E0H-2.3).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct RelationshipGraph {
    /// One edge per usable relationship between two different datasets, and two for a
    /// `OneToOne` relationship, one in each direction (OSS-5.3), ordered by relationship name.
    pub edges: Vec<GraphEdge>,
    /// What each dataset of the graph reaches, and with how many paths (E0E-6).
    pub reachability: Reachability,
    /// Every pair of datasets with more than one path, ordered by `from`, then `to`.
    pub several_paths: Vec<DatasetPair>,
}

/// An edge of the graph: one relationship, from the many side to the one side. The two edges
/// of a `OneToOne` relationship share its name (OSS-5.3).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraphEdge {
    /// The relationship, which names the edge.
    pub relationship: NormalizedName,
    /// The dataset on the many side.
    pub from: NormalizedName,
    /// The dataset on the one side.
    pub to: NormalizedName,
    /// Whether `from_columns` also matches a key of `from` (E0E-3.8).
    pub one_to_one: bool,
}

/// The position of a dataset among the datasets of a [`Reachability`], which are ordered by
/// name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct GraphDatasetIndex(usize);

impl GraphDatasetIndex {
    /// The position, counted from 0.
    #[must_use]
    pub fn position(self) -> usize {
        self.0
    }
}

/// What each dataset of the graph reaches, and whether one path or more lead there (E0E-6).
///
/// The datasets of the graph are ordered by name (E0H-1.4); each one has two sets of
/// datasets, one bit per dataset: those it reaches, and those it reaches by more than one
/// path. So whether one dataset reaches another is decided in constant time (R13).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Reachability {
    datasets: Vec<NormalizedName>,
    reached: Vec<DatasetSet>,
    several: Vec<DatasetSet>,
}

impl Reachability {
    /// The reachability of the graph whose datasets are `datasets`, ordered by name without
    /// repeats, where the dataset at position `i` reaches each dataset `reached[i]` lists by
    /// position, with its path count. A position past the end of `datasets` is ignored.
    #[must_use]
    pub fn new(datasets: Vec<NormalizedName>, reached: &[Vec<(usize, PathCount)>]) -> Self {
        let size = datasets.len();
        let mut all = vec![DatasetSet::empty(size); size];
        let mut several = vec![DatasetSet::empty(size); size];
        for (source, targets) in reached.iter().enumerate().take(size) {
            for (target, paths) in targets {
                if let Some(set) = all.get_mut(source) {
                    set.insert(*target);
                }
                if *paths == PathCount::Several
                    && let Some(set) = several.get_mut(source)
                {
                    set.insert(*target);
                }
            }
        }
        Self {
            datasets,
            reached: all,
            several,
        }
    }

    /// The datasets of the graph, ordered by name.
    #[must_use]
    pub fn datasets(&self) -> &[NormalizedName] {
        &self.datasets
    }

    /// The position of the dataset `name`, when it is a dataset of the graph.
    #[must_use]
    pub fn index_of(&self, name: &NormalizedName) -> Option<GraphDatasetIndex> {
        self.datasets
            .binary_search(name)
            .ok()
            .map(GraphDatasetIndex)
    }

    /// The name of the dataset at `index`.
    #[must_use]
    pub fn name_of(&self, index: GraphDatasetIndex) -> Option<&NormalizedName> {
        self.datasets.get(index.0)
    }

    /// How many paths lead from `from` to `to`, a different dataset; `None` when `to` is not
    /// reached from `from`. Constant time.
    #[must_use]
    pub fn paths(&self, from: GraphDatasetIndex, to: GraphDatasetIndex) -> Option<PathCount> {
        let reached = self.reached.get(from.0)?.contains(to.0);
        let several = self
            .several
            .get(from.0)
            .is_some_and(|set| set.contains(to.0));
        match (reached, several) {
            (false, _) => None,
            (true, false) => Some(PathCount::One),
            (true, true) => Some(PathCount::Several),
        }
    }

    /// The datasets `from` reaches, ordered by name, each with its path count.
    pub fn reached(
        &self,
        from: GraphDatasetIndex,
    ) -> impl Iterator<Item = (GraphDatasetIndex, PathCount)> + '_ {
        self.reached
            .get(from.0)
            .into_iter()
            .flat_map(DatasetSet::members)
            .filter_map(move |position| {
                let to = GraphDatasetIndex(position);
                self.paths(from, to).map(|paths| (to, paths))
            })
    }
}

/// A set of datasets of a [`Reachability`], one bit per position.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
struct DatasetSet(Vec<u64>);

impl DatasetSet {
    const BITS: usize = 64;

    fn empty(size: usize) -> Self {
        Self(vec![0; size.div_ceil(Self::BITS)])
    }

    fn insert(&mut self, position: usize) {
        if let Some(word) = self.0.get_mut(position / Self::BITS) {
            *word |= 1 << (position % Self::BITS);
        }
    }

    fn contains(&self, position: usize) -> bool {
        self.0
            .get(position / Self::BITS)
            .is_some_and(|word| word & (1 << (position % Self::BITS)) != 0)
    }

    /// The positions in the set, in increasing order.
    #[expect(
        clippy::arithmetic_side_effects,
        reason = "a word is decremented only when it is not zero, and each member rebuilt from \
                  its word index and bit is a position that was inserted as a usize"
    )]
    fn members(&self) -> impl Iterator<Item = usize> + '_ {
        self.0.iter().enumerate().flat_map(|(index, word)| {
            let mut rest = *word;
            std::iter::from_fn(move || {
                if rest == 0 {
                    return None;
                }
                let bit = rest.trailing_zeros() as usize;
                rest &= rest - 1;
                Some(index * Self::BITS + bit)
            })
        })
    }
}

/// How many paths lead from one dataset to another (E0E-6).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PathCount {
    /// Exactly one.
    One,
    /// More than one (E0E-4.1).
    Several,
}

/// An ordered pair of datasets.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct DatasetPair {
    /// Where paths start.
    pub from: NormalizedName,
    /// Where paths end.
    pub to: NormalizedName,
}

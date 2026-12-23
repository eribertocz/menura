//! The authorized subgraph (E2-4.8): a view of the user's roles over an index of the model
//! built once per handle, so that a compilation decides only the datasets and relationships
//! it asks about, never the whole model (R12, R13).

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

use menura_model::internal_model::{GraphEdge, NormalizedName, RelationshipGraph, RoleName};

/// Which users a dataset admits (SCY-3): the subgraph's rule for one dataset.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DatasetRule {
    /// No user: a dataset without `access` (SCY-3.0) or an `internal` one (E2-4.6).
    Denied,
    /// Every user with a security context (`authenticated`).
    Authenticated,
    /// The users who hold at least one of these roles (`roles`).
    Roles(Vec<RoleName>),
}

/// The subgraph's rule for one relationship (E2-4.8): the datasets of its two ends, which must
/// both be authorized, and the role sets of the restrictions that protect its keys and time
/// fields, of each of which the user must hold a role (E2-4.2, SCY-3.1a).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelationshipRule {
    /// The `from` and `to` datasets, or `None` for a relationship authorized whatever its ends.
    pub ends: Option<(NormalizedName, NormalizedName)>,
    /// One role set per restriction that protects what the relationship reads.
    pub guards: Vec<Vec<RoleName>>,
}

/// What the authorized subgraph reads from one model, whoever the user is: the rule of each
/// dataset and relationship, and the edges of the relationship graph indexed by the dataset
/// they leave and by their relationship. Built once per handle.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SubgraphIndex {
    datasets: BTreeMap<NormalizedName, DatasetRule>,
    relationships: BTreeMap<NormalizedName, RelationshipRule>,
    /// The positions in `graph.edges` of the edges leaving each dataset, in graph order.
    leaving: BTreeMap<NormalizedName, Vec<usize>>,
    /// The positions in `graph.edges` of the edges of each relationship, in graph order.
    by_relationship: BTreeMap<NormalizedName, Vec<usize>>,
    /// The relationships whose `from` is each dataset, ordered by name.
    by_from: BTreeMap<NormalizedName, Vec<NormalizedName>>,
}

impl SubgraphIndex {
    /// The index of the datasets `datasets` and relationships `relationships`, each with its
    /// rule, over the edges of `graph`. A name given twice keeps its last rule.
    #[must_use]
    pub fn new(
        datasets: impl IntoIterator<Item = (NormalizedName, DatasetRule)>,
        relationships: impl IntoIterator<Item = (NormalizedName, RelationshipRule)>,
        graph: &RelationshipGraph,
    ) -> Self {
        let mut leaving: BTreeMap<NormalizedName, Vec<usize>> = BTreeMap::new();
        let mut by_relationship: BTreeMap<NormalizedName, Vec<usize>> = BTreeMap::new();
        for (position, edge) in graph.edges.iter().enumerate() {
            leaving.entry(edge.from.clone()).or_default().push(position);
            by_relationship
                .entry(edge.relationship.clone())
                .or_default()
                .push(position);
        }
        let relationships: BTreeMap<NormalizedName, RelationshipRule> =
            relationships.into_iter().collect();
        let mut by_from: BTreeMap<NormalizedName, Vec<NormalizedName>> = BTreeMap::new();
        for (name, rule) in &relationships {
            if let Some((from, _)) = &rule.ends {
                by_from.entry(from.clone()).or_default().push(name.clone());
            }
        }
        Self {
            datasets: datasets.into_iter().collect(),
            relationships,
            leaving,
            by_relationship,
            by_from,
        }
    }
}

/// The datasets the user may use and the relationships between two of them (E2-4.8): the
/// user's roles over the [`SubgraphIndex`] of the model. Cloning it shares the index.
#[derive(Clone, Default)]
pub struct AuthorizedSubgraph {
    index: Arc<SubgraphIndex>,
    /// The user's roles, ordered, without repeats.
    roles: Arc<[RoleName]>,
}

impl AuthorizedSubgraph {
    /// The subgraph of a user holding `roles` over `index`.
    #[must_use]
    pub fn of(index: Arc<SubgraphIndex>, roles: impl IntoIterator<Item = RoleName>) -> Self {
        let mut roles: Vec<RoleName> = roles.into_iter().collect();
        roles.sort();
        roles.dedup();
        Self {
            index,
            roles: roles.into(),
        }
    }

    /// The subgraph of exactly `datasets` and `relationships`, such as a test builds, over no
    /// edge: each relationship is authorized whatever its ends, and [`Self::leaving`] and
    /// [`Self::edges_of`] find nothing. [`Self::over`] also indexes the edges of a graph.
    #[must_use]
    pub fn new(datasets: Vec<NormalizedName>, relationships: Vec<NormalizedName>) -> Self {
        Self::over(&RelationshipGraph::default(), datasets, relationships)
    }

    /// The subgraph of exactly `datasets` and `relationships` over the edges of `graph`, such
    /// as a test builds: each relationship is authorized whatever its ends.
    #[must_use]
    pub fn over(
        graph: &RelationshipGraph,
        datasets: Vec<NormalizedName>,
        relationships: Vec<NormalizedName>,
    ) -> Self {
        let datasets = datasets
            .into_iter()
            .map(|name| (name, DatasetRule::Authenticated));
        let open = || RelationshipRule {
            ends: None,
            guards: Vec::new(),
        };
        let relationships = relationships.into_iter().map(|name| (name, open()));
        Self::of(
            Arc::new(SubgraphIndex::new(datasets, relationships, graph)),
            [],
        )
    }

    /// Whether the dataset `name` is authorized: its `access` admits the user (SCY-3).
    #[must_use]
    pub fn contains_dataset(&self, name: &NormalizedName) -> bool {
        match self.index.datasets.get(name) {
            Some(DatasetRule::Authenticated) => true,
            Some(DatasetRule::Roles(roles)) => self.holds_any(roles),
            Some(DatasetRule::Denied) | None => false,
        }
    }

    /// Whether the relationship `name` is authorized: both of its ends are authorized
    /// datasets, and the user may read its keys and time fields (E2-4.8).
    #[must_use]
    pub fn contains_relationship(&self, name: &NormalizedName) -> bool {
        self.index.relationships.get(name).is_some_and(|rule| {
            rule.ends
                .as_ref()
                .is_none_or(|(from, to)| self.contains_dataset(from) && self.contains_dataset(to))
                && rule.guards.iter().all(|roles| self.holds_any(roles))
        })
    }

    /// The authorized datasets, ordered by name. This reads every dataset of the model, so a
    /// compilation asks [`Self::contains_dataset`] instead.
    #[must_use]
    pub fn datasets(&self) -> Vec<NormalizedName> {
        self.index
            .datasets
            .keys()
            .filter(|name| self.contains_dataset(name))
            .cloned()
            .collect()
    }

    /// The authorized relationships, ordered by name. This reads every relationship of the
    /// model, so a compilation asks [`Self::contains_relationship`] instead.
    #[must_use]
    pub fn relationships(&self) -> Vec<NormalizedName> {
        self.index
            .relationships
            .keys()
            .filter(|name| self.contains_relationship(name))
            .cloned()
            .collect()
    }

    /// The authorized relationships whose `from` is the dataset `from`, ordered by name. A
    /// relationship of a subgraph built by [`Self::new`] or [`Self::over`] has no ends, so it
    /// is never found here.
    pub fn relationships_from<'subgraph>(
        &'subgraph self,
        from: &NormalizedName,
    ) -> impl Iterator<Item = &'subgraph NormalizedName> + use<'subgraph> {
        self.index
            .by_from
            .get(from)
            .into_iter()
            .flatten()
            .filter(|name| self.contains_relationship(name))
    }

    /// The edges of `graph`, the graph the index was built over, that leave `from` and whose
    /// relationship is authorized, in graph order (by relationship name).
    pub fn leaving<'subgraph, 'graph>(
        &'subgraph self,
        graph: &'graph RelationshipGraph,
        from: &NormalizedName,
    ) -> impl Iterator<Item = &'graph GraphEdge> + use<'subgraph, 'graph> {
        self.edges(graph, self.index.leaving.get(from))
    }

    /// The edges of `graph`, the graph the index was built over, of the relationship `name`
    /// when it is authorized: two for a `OneToOne` relationship (OSS-5.3), in graph order.
    pub fn edges_of<'subgraph, 'graph>(
        &'subgraph self,
        graph: &'graph RelationshipGraph,
        name: &NormalizedName,
    ) -> impl Iterator<Item = &'graph GraphEdge> + use<'subgraph, 'graph> {
        self.edges(graph, self.index.by_relationship.get(name))
    }

    /// The edges of `graph` at `positions` whose relationship is authorized.
    fn edges<'subgraph, 'graph>(
        &'subgraph self,
        graph: &'graph RelationshipGraph,
        positions: Option<&'subgraph Vec<usize>>,
    ) -> impl Iterator<Item = &'graph GraphEdge> + use<'subgraph, 'graph> {
        positions
            .into_iter()
            .flatten()
            .filter_map(|position| graph.edges.get(*position))
            .filter(|edge| self.contains_relationship(&edge.relationship))
    }

    /// Whether the user holds one of `roles`.
    fn holds_any(&self, roles: &[RoleName]) -> bool {
        roles
            .iter()
            .any(|role| self.roles.binary_search(role).is_ok())
    }
}

/// Two subgraphs are equal when they authorize the same datasets and relationships.
impl PartialEq for AuthorizedSubgraph {
    fn eq(&self, other: &Self) -> bool {
        self.datasets() == other.datasets() && self.relationships() == other.relationships()
    }
}

impl Eq for AuthorizedSubgraph {}

impl fmt::Debug for AuthorizedSubgraph {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AuthorizedSubgraph")
            .field("datasets", &self.datasets())
            .field("relationships", &self.relationships())
            .finish()
    }
}

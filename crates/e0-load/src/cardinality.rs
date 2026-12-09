//! The `cardinality` of a relationship, which sets the direction of its steps (OSS-5.3).

use crate::nodes::{member, text};
use crate::read::Node;

/// The `cardinality` of a relationship (OSS-5.3). The 0.1.1 format has none, so every
/// relationship there is [`Cardinality::ManyToOne`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Cardinality {
    /// `ManyToOne`, or no `cardinality`: one edge from `from` to `to`.
    ManyToOne,
    /// `OneToMany`: one edge from `to` to `from`, the relationship read with its sides
    /// exchanged.
    OneToMany,
    /// `OneToOne`: two edges, one in each direction.
    OneToOne,
}

impl Cardinality {
    /// The value written as `cardinality`, when it has one.
    pub(crate) fn as_written(self) -> &'static str {
        match self {
            Self::ManyToOne => "ManyToOne",
            Self::OneToMany => "OneToMany",
            Self::OneToOne => "OneToOne",
        }
    }
}

/// The `cardinality` of the relationship `relationship`. The structure is already valid
/// (OSS-5.1), so a value is one of the schema enumeration; no value is `ManyToOne`.
pub(crate) fn cardinality(relationship: &Node) -> Cardinality {
    match text(member(relationship, "cardinality")) {
        Some("OneToMany") => Cardinality::OneToMany,
        Some("OneToOne") => Cardinality::OneToOne,
        _ => Cardinality::ManyToOne,
    }
}

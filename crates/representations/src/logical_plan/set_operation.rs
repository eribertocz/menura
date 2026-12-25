//! The kind of a set operation of a query and of a `SetOperation` node (E4-3.19, SQN-5).

/// A set operator (SQN-5.1). In a plan, `UNION ALL` is a `Concatenate`, never a
/// `SetOperation` (SQN-5.5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SetOperator {
    /// `UNION`: distinct only.
    Union,
    /// `INTERSECT`.
    Intersect,
    /// `EXCEPT`.
    Except,
}

impl SetOperator {
    /// The operator as SQL writes it.
    #[must_use]
    pub fn keyword(self) -> &'static str {
        match self {
            Self::Union => "UNION",
            Self::Intersect => "INTERSECT",
            Self::Except => "EXCEPT",
        }
    }
}

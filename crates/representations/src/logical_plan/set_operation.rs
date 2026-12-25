//! The kind of a `SetOperation` node (E4-3.19, SQN-5).

/// A set operator other than `UNION ALL`, which is a `Concatenate` (SQN-5.5).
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

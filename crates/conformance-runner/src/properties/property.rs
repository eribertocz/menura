//! The properties of T4 that generated input sets are checked against.

/// A property of T4.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Property {
    /// T6, the security property.
    Security,
    /// T7, policy nodes survive E5.
    PolicyNodes,
    /// T8, determinism on generated inputs.
    Determinism,
}

impl Property {
    /// Every property with a corpus folder, in order.
    pub const ALL: [Self; 3] = [Self::Security, Self::PolicyNodes, Self::Determinism];

    /// The rule ID of the property.
    #[must_use]
    pub fn rule(self) -> &'static str {
        match self {
            Self::Security => "T6",
            Self::PolicyNodes => "T7",
            Self::Determinism => "T8",
        }
    }

    /// The folder of the property's failure corpus under `conformance/properties/` (T10).
    #[must_use]
    pub fn folder(self) -> &'static str {
        match self {
            Self::Security => "security",
            Self::PolicyNodes => "policy-nodes",
            Self::Determinism => "determinism",
        }
    }

    /// The property whose corpus folder or rule ID is `name`.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|property| property.folder() == name || property.rule() == name)
    }
}

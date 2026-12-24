//! Constructors of the parts of `menura.migration_report`.

use crate::types::migration_report::{MigrationChange, MigrationRule};

impl MigrationChange {
    /// Builds a `MigrationChange` from its members `pointer`, `rule`, `from` and `to`.
    #[must_use]
    pub fn new(
        pointer: impl Into<String>,
        rule: MigrationRule,
        from: impl Into<String>,
        to: impl Into<String>,
    ) -> Self {
        Self {
            pointer: pointer.into(),
            rule,
            from: from.into(),
            to: to.into(),
        }
    }
}

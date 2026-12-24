//! The runtime errors of semi-additive metrics (E6-4.6b, E6-7.5, ADD-7).

use menura_model::internal_model::NormalizedName;

use crate::dialect::Dialect;

#[cfg(test)]
mod tests;

/// A runtime condition of a semi-additive metric that its rule turns into an error (ADD-7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdditivityCondition {
    /// `RADD-01`: `missing: error` and an expected entity has no row.
    MissingEntity,
    /// `RADD-02`: `unexpected: error` and an unexpected row exists.
    UnexpectedRow,
    /// `RADD-03`: `nulls: error` and a NULL value exists.
    NullValue,
    /// `RADD-04`: `on_stale: error` and a carried value is too old.
    StaleValue,
}

impl AdditivityCondition {
    /// Every condition, in code order.
    pub const ALL: [Self; 4] = [
        Self::MissingEntity,
        Self::UnexpectedRow,
        Self::NullValue,
        Self::StaleValue,
    ];

    /// The code and condition text of ADD-7, backticks removed (E6-4.6b).
    fn code_and_condition(self) -> &'static str {
        match self {
            Self::MissingEntity => "RADD-01: missing: error and an expected entity has no row",
            Self::UnexpectedRow => "RADD-02: unexpected: error and an unexpected row exists",
            Self::NullValue => "RADD-03: nulls: error and a NULL value exists",
            Self::StaleValue => "RADD-04: on_stale: error and a carried value is too old",
        }
    }

    /// The SQL that raises this condition in the semi-additive metric `metric`, named by its
    /// normalized name, for a row where `condition` holds, as `dialect` raises it. The text is
    /// a literal, never a parameter (E6-4.11, EXT-1).
    #[must_use]
    pub fn raise_sql(
        self,
        dialect: &dyn Dialect,
        metric: &NormalizedName,
        condition: &str,
    ) -> String {
        dialect.raise(condition, &self.message(metric))
    }

    /// The code-and-message text of this condition in the metric `metric`, as a literal of
    /// `dialect` (E6-4.11). The texts of the four codes sort in code order.
    #[must_use]
    pub fn message_sql(self, dialect: &dyn Dialect, metric: &NormalizedName) -> String {
        dialect.text_literal(&self.message(metric))
    }

    /// The code-and-message text of this condition in the metric `metric`.
    fn message(self, metric: &NormalizedName) -> String {
        format!(
            "{} in metric {}",
            self.code_and_condition(),
            metric.as_str()
        )
    }
}

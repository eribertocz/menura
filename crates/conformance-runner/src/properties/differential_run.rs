//! A run of the generated differential test (CS-4.7): the input sets generated from a seed
//! (T9), each compared with the oracle on `DuckDB` and, when a server is given, on
//! `ClickHouse`.

use std::fmt;

use crate::clickhouse::ClickhouseServer;
use crate::properties::check::{
    ClickhouseTarget, DialectViolation, Differential, Violation, check_differential,
};
use crate::properties::generate;

/// One input set whose rows differ from the oracle's, or that fails otherwise.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Divergence {
    /// The seed.
    pub seed: u64,
    /// The index of the input set.
    pub index: u64,
    /// The dialect that fails: `DuckDB` or `ClickHouse`.
    pub dialect: &'static str,
    /// Why it fails, without any value of the input set.
    pub violation: Violation,
}

/// What a run compared and found.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DifferentialSummary {
    /// The failures, in the order found.
    pub divergences: Vec<Divergence>,
    /// How many input sets agreed with the oracle on every dialect run.
    pub agreed: usize,
    /// How many queries the oracle declined.
    pub declined: usize,
    /// How many queries did not compile, with an error other than `E_INTERNAL`.
    pub not_compiled: usize,
    /// How many input sets agreed on `DuckDB` while `ClickHouse` declined the query.
    pub clickhouse_declined: usize,
}

/// Compares the `count` input sets of `seed` with the oracle, on `DuckDB` and on `clickhouse`
/// when it is given.
#[must_use]
pub fn run_differential(
    seed: u64,
    count: u64,
    clickhouse: Option<&ClickhouseServer>,
) -> DifferentialSummary {
    let mut summary = DifferentialSummary::default();
    for index in 0..count {
        let target = clickhouse.map(|server| ClickhouseTarget {
            server,
            session_id: format!("menura-differential-{seed}-{index}"),
        });
        match check_differential(&generate(seed, index), target) {
            Ok(Differential::Agreed) => summary.agreed += 1,
            Ok(Differential::Declined) => summary.declined += 1,
            Ok(Differential::NotCompiled) => summary.not_compiled += 1,
            Ok(Differential::ClickhouseDeclined) => summary.clickhouse_declined += 1,
            Err(DialectViolation { dialect, violation }) => summary.divergences.push(Divergence {
                seed,
                index,
                dialect,
                violation,
            }),
        }
    }
    summary
}

impl fmt::Display for Divergence {
    /// The rule, the seed, the index, the dialect and the first error code, never the input
    /// (CI-7.4).
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "CS-4.7 seed {} input set {} on {}: {}",
            self.seed, self.index, self.dialect, self.violation
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cs_4_7_a_divergence_names_its_seed_and_input_set_only() {
        let divergence = Divergence {
            seed: 20_261_224,
            index: 7,
            dialect: "ClickHouse",
            violation: Violation {
                code: "rows".to_owned(),
                reason: "the rows differ from the oracle's".to_owned(),
            },
        };
        assert_eq!(
            divergence.to_string(),
            "CS-4.7 seed 20261224 input set 7 on ClickHouse: rows: the rows differ from the oracle's"
        );
    }
}

//! The measured calls of the model-size sweep (R8) and the sizes at which each one runs.

use crate::model_shape::SweepSize;

/// One measured call of R8.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SweepCall {
    /// `load` of M(f).
    Load,
    /// The compilation of `q01_dimension_only` on M(f).
    DimensionOnly,
    /// The compilation of `q03_propagated_policy` on M(f).
    PropagatedPolicy,
    /// The compilation of `q04_star_dimensions` on M(f).
    StarDimensions,
    /// The compilation of `q16_chain_end` on M(f).
    ChainEnd,
    /// The compilation of the `COUNT` query on L(16f).
    LatticeCount,
}

impl SweepCall {
    /// Every measured call, in the order one sweep process makes them.
    pub const ALL: [Self; 6] = [
        Self::Load,
        Self::DimensionOnly,
        Self::PropagatedPolicy,
        Self::StarDimensions,
        Self::ChainEnd,
        Self::LatticeCount,
    ];

    /// The name of the call in reports: `load`, or the name of its query.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Load => "load",
            Self::DimensionOnly => "q01_dimension_only",
            Self::PropagatedPolicy => "q03_propagated_policy",
            Self::StarDimensions => "q04_star_dimensions",
            Self::ChainEnd => "q16_chain_end",
            Self::LatticeCount => "lattice_count",
        }
    }

    /// Whether the sweep makes this call at `size`. Until shared visible rows and pruning
    /// (#945), `q16_chain_end` runs on M(1) and M(2) only, `q03_propagated_policy` and
    /// `q04_star_dimensions` on M(1), M(2) and M(4), and no lattice call runs: their planning
    /// and SQL do not finish on the larger sizes within the time and memory of the CI job
    /// (audit of 2026-12-14, C.03, E.08; on M(10), `q03_propagated_policy` needs more than
    /// 14 GiB natively and would take about 40 minutes under Callgrind). #945 turns them on
    /// here.
    #[must_use]
    pub const fn runs_at(self, size: SweepSize) -> bool {
        match self {
            Self::Load | Self::DimensionOnly => true,
            Self::PropagatedPolicy | Self::StarDimensions => !matches!(size, SweepSize::Ten),
            Self::ChainEnd => matches!(size, SweepSize::One | SweepSize::Two),
            Self::LatticeCount => false,
        }
    }

    /// Whether the call is a compilation, whose `sql` byte length R9 also measures.
    #[must_use]
    pub const fn compiles(self) -> bool {
        !matches!(self, Self::Load)
    }

    /// Whether a failing R9 or R11 check of this call fails the build. Until shared visible
    /// rows and pruning (#945) and the per-handle index (#953), only `load` and
    /// `q01_dimension_only` are checked; the measures of the other calls are reported next to
    /// R10, R12 and R14, without failing. #945 and #953 turn the others on here.
    #[must_use]
    pub const fn is_checked(self) -> bool {
        matches!(self, Self::Load | Self::DimensionOnly)
    }

    /// Whether the R9 check of the byte length of its `sql` is the R14 check, reported and
    /// not yet failing the build (#945): `q16_chain_end` and the lattice query.
    #[must_use]
    pub const fn sql_length_is_r14(self) -> bool {
        matches!(self, Self::ChainEnd | Self::LatticeCount)
    }

    /// The call named `name` (see [`SweepCall::name`]).
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|call| call.name() == name)
    }

    /// The calls the sweep makes at `size` within `scope`, in order.
    #[must_use]
    pub fn running_at(size: SweepSize, scope: SweepScope) -> Vec<Self> {
        Self::ALL
            .into_iter()
            .filter(|call| call.runs_at(size))
            .filter(|call| scope == SweepScope::AllCalls || *call == Self::Load)
            .collect()
    }
}

/// Which calls one sweep process makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SweepScope {
    /// `load` alone: the process whose peak memory R11 checks.
    LoadOnly,
    /// Every call that runs at the size.
    AllCalls,
}

impl SweepScope {
    /// The command-line name of the child command of this scope: `sweep-run` makes every call,
    /// `load-run` makes `load` alone.
    #[must_use]
    pub const fn command(self) -> &'static str {
        match self {
            Self::LoadOnly => "load-run",
            Self::AllCalls => "sweep-run",
        }
    }
}

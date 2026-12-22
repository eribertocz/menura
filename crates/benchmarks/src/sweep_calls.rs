//! The measured calls of the model-size sweep (R8), each made at every size.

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

    /// Whether the call is a compilation, whose `sql` byte length R9 also measures.
    #[must_use]
    pub const fn compiles(self) -> bool {
        !matches!(self, Self::Load)
    }

    /// Whether the R9 check of the byte length of its `sql` is the R14 check:
    /// `q16_chain_end` and the lattice query.
    #[must_use]
    pub const fn sql_length_is_r14(self) -> bool {
        matches!(self, Self::ChainEnd | Self::LatticeCount)
    }

    /// Whether a failing R9 check of its instructions fails the build: for every call but the
    /// lattice query, whose instruction count R9, as amended by #975, reports and fails nothing
    /// on. This is final, not a waiver. Every compile result carries the handle's load
    /// warnings, and those of L(16f) hold one `W0E-01` per pair of datasets with more than one
    /// path (E0E-6), quadratic by definition; the `sql` length (R14) and peak memory (R11) of
    /// the lattice query are checked like every call's.
    #[must_use]
    pub const fn instructions_are_checked(self) -> bool {
        !matches!(self, Self::LatticeCount)
    }

    /// The call named `name` (see [`SweepCall::name`]).
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|call| call.name() == name)
    }

    /// The calls one sweep process of `scope` makes, at every size, in order.
    #[must_use]
    pub fn within(scope: SweepScope) -> Vec<Self> {
        Self::ALL
            .into_iter()
            .filter(|call| match scope {
                SweepScope::LoadOnly => *call == Self::Load,
                SweepScope::ModelCalls => *call != Self::LatticeCount,
                SweepScope::LatticeCalls => *call == Self::LatticeCount,
            })
            .collect()
    }
}

/// Which calls one sweep process makes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SweepScope {
    /// `load` alone on M(f).
    LoadOnly,
    /// Every call on M(f): `load` and the reference queries.
    ModelCalls,
    /// The lattice query on L(16f), in a process of its own (R11).
    LatticeCalls,
}

impl SweepScope {
    /// Every scope whose processes, together, make every call of R8 once.
    pub const MEASURED: [Self; 2] = [Self::ModelCalls, Self::LatticeCalls];

    /// The command-line name of the child command of this scope: `load-run` makes `load` alone,
    /// `sweep-run` every call on M(f), `lattice-run` the lattice query on L(16f).
    #[must_use]
    pub const fn command(self) -> &'static str {
        match self {
            Self::LoadOnly => "load-run",
            Self::ModelCalls => "sweep-run",
            Self::LatticeCalls => "lattice-run",
        }
    }
}

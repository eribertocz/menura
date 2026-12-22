//! The fixed parameters of a generated benchmark model (R4, R5).

/// The fixed parameters from which a benchmark model is generated (R4).
///
/// A model has one fact dataset `sales` in a star with `star_datasets` dimension datasets and
/// at the head of a chain of `chain_datasets` datasets, all joined by many-to-one
/// relationships; a fact dataset `stock` for the semi-additive metrics; and two summaries of
/// `sales`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelShape {
    /// Name of the semantic model.
    pub name: &'static str,
    /// Dimension datasets in the star around `sales`.
    pub star_datasets: usize,
    /// Datasets in the chain that starts at `sales`.
    pub chain_datasets: usize,
    /// Fields of every dataset together.
    pub total_fields: usize,
    /// Base metrics on `sales`.
    pub base_metrics: usize,
    /// Derived metrics over two base metrics.
    pub derived_metrics: usize,
    /// Semi-additive metrics on `stock`.
    pub semi_additive_metrics: usize,
    /// Context metrics over a base metric.
    pub context_metrics: usize,
    /// Star datasets, from the first, that declare a row policy propagated to `sales`.
    pub row_policy_datasets: usize,
}

/// Datasets that are neither in the star nor in the chain: `sales`, `stock` and two summaries.
pub(crate) const OTHER_DATASETS: usize = 4;

impl ModelShape {
    /// The reference benchmark model of R5: 50 datasets, 500 fields, 100 metrics and row
    /// policies on 10 datasets.
    #[must_use]
    pub const fn reference() -> Self {
        Self {
            name: "benchmark",
            star_datasets: 30,
            chain_datasets: 16,
            total_fields: 500,
            base_metrics: 60,
            derived_metrics: 20,
            semi_additive_metrics: 10,
            context_metrics: 10,
            row_policy_datasets: 10,
        }
    }

    /// The R1 model: 500 datasets and 5,000 fields of the same kinds as the reference model.
    #[must_use]
    pub const fn r1() -> Self {
        Self {
            name: "benchmark_r1",
            star_datasets: 300,
            chain_datasets: 196,
            total_fields: 5000,
            base_metrics: 600,
            derived_metrics: 200,
            semi_additive_metrics: 100,
            context_metrics: 100,
            row_policy_datasets: 100,
        }
    }

    /// The sweep model M(f) of R8: every count of the R1 model multiplied by the factor of
    /// `size`, so M(1) is the R1 model and M(10) has 5,000 datasets.
    #[must_use]
    pub const fn sweep(size: SweepSize) -> Self {
        let r1 = Self::r1();
        let factor = size.factor();
        Self {
            name: size.model_name(),
            star_datasets: r1.star_datasets * factor,
            chain_datasets: r1.chain_datasets * factor,
            total_fields: r1.total_fields * factor,
            base_metrics: r1.base_metrics * factor,
            derived_metrics: r1.derived_metrics * factor,
            semi_additive_metrics: r1.semi_additive_metrics * factor,
            context_metrics: r1.context_metrics * factor,
            row_policy_datasets: r1.row_policy_datasets * factor,
        }
    }

    /// Every dataset of the model, summaries included.
    #[must_use]
    pub const fn datasets(&self) -> usize {
        self.star_datasets + self.chain_datasets + OTHER_DATASETS
    }

    /// Every metric of the model.
    #[must_use]
    pub const fn metrics(&self) -> usize {
        self.base_metrics + self.derived_metrics + self.semi_additive_metrics + self.context_metrics
    }
}

/// One size f of the model-size sweep of R8: the factor every R1 count is multiplied by.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SweepSize {
    /// f = 1: the R1 model.
    One,
    /// f = 2.
    Two,
    /// f = 4.
    Four,
    /// f = 10.
    Ten,
}

impl SweepSize {
    /// Every size of the sweep, in increasing order (R9 compares consecutive ones).
    pub const ALL: [Self; 4] = [Self::One, Self::Two, Self::Four, Self::Ten];

    /// The factor f.
    #[must_use]
    pub const fn factor(self) -> usize {
        match self {
            Self::One => 1,
            Self::Two => 2,
            Self::Four => 4,
            Self::Ten => 10,
        }
    }

    /// The size whose factor is `factor`, if the sweep has one.
    ///
    /// # Example
    ///
    /// ```
    /// use menura_benchmarks::SweepSize;
    ///
    /// assert_eq!(SweepSize::of_factor(4), Some(SweepSize::Four));
    /// assert_eq!(SweepSize::of_factor(3), None);
    /// ```
    #[must_use]
    pub fn of_factor(factor: usize) -> Option<Self> {
        Self::ALL.into_iter().find(|size| size.factor() == factor)
    }

    /// The name of the semantic model M(f): the R1 model's name for f = 1.
    #[must_use]
    pub const fn model_name(self) -> &'static str {
        match self {
            Self::One => "benchmark_r1",
            Self::Two => "benchmark_m02",
            Self::Four => "benchmark_m04",
            Self::Ten => "benchmark_m10",
        }
    }

    /// The name of the lattice model L(16f).
    #[must_use]
    pub const fn lattice_name(self) -> &'static str {
        match self {
            Self::One => "lattice_016",
            Self::Two => "lattice_032",
            Self::Four => "lattice_064",
            Self::Ten => "lattice_160",
        }
    }

    /// The number of layers k = 16f of the lattice model L(16f).
    #[must_use]
    pub const fn lattice_layers(self) -> usize {
        16 * self.factor()
    }
}

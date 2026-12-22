//! The pass conditions of R9, R11 and R12.

/// The allowance per step of R9, as a ratio: 110 %.
const STEP_ALLOWANCE: (u128, u128) = (11, 10);
/// The largest cost(10) / cost(1) of R9.
const RANGE_LIMIT: u128 = 12;
/// The fixed part of the R11 budget: 64 MiB.
pub const R11_FIXED_BYTES: u64 = 64 * 1024 * 1024;
/// The part of the R11 budget per input byte.
pub const R11_BYTES_PER_INPUT_BYTE: u64 = 64;

/// Whether one step of R9 passes: from size `f` at `cost_f` to the larger size `g` at
/// `cost_g`, cost(g) ≤ cost(f) × (g / f) × 1.10.
///
/// # Example
///
/// ```
/// use menura_benchmarks::r9_step_passes;
///
/// assert!(r9_step_passes((1, 100), (2, 220)));
/// assert!(!r9_step_passes((1, 100), (2, 221)));
/// assert!(r9_step_passes((4, 400), (10, 1100)));
/// ```
#[must_use]
pub fn r9_step_passes((f, cost_f): (usize, u64), (g, cost_g): (usize, u64)) -> bool {
    let (numerator, denominator) = STEP_ALLOWANCE;
    u128::from(cost_g) * widen(f) * denominator <= u128::from(cost_f) * widen(g) * numerator
}

/// Whether the whole range of R9 passes: cost(10) ≤ 12 × cost(1).
///
/// # Example
///
/// ```
/// use menura_benchmarks::r9_range_passes;
///
/// assert!(r9_range_passes(100, 1200));
/// assert!(!r9_range_passes(100, 1201));
/// ```
#[must_use]
pub fn r9_range_passes(cost_1: u64, cost_10: u64) -> bool {
    u128::from(cost_10) <= u128::from(cost_1) * RANGE_LIMIT
}

/// The R11 budget for a process that generated `input_bytes` of model and catalog schema
/// documents: 64 MiB plus 64 times that length.
#[must_use]
pub fn r11_budget(input_bytes: usize) -> u64 {
    let input = u64::try_from(input_bytes).unwrap_or(u64::MAX);
    R11_FIXED_BYTES.saturating_add(input.saturating_mul(R11_BYTES_PER_INPUT_BYTE))
}

/// Whether a peak resident set size of `peak_bytes` is under the R11 budget of `input_bytes`.
///
/// # Example
///
/// ```
/// use menura_benchmarks::r11_passes;
///
/// assert!(r11_passes(64 * 1024 * 1024 + 639, 10));
/// assert!(!r11_passes(64 * 1024 * 1024 + 640, 10));
/// ```
#[must_use]
pub fn r11_passes(peak_bytes: u64, input_bytes: usize) -> bool {
    peak_bytes < r11_budget(input_bytes)
}

/// Whether R12 passes: the instructions of `q01_dimension_only` on M(10) are at most 1.5
/// times its instructions on M(1).
///
/// # Example
///
/// ```
/// use menura_benchmarks::r12_passes;
///
/// assert!(r12_passes(100, 150));
/// assert!(!r12_passes(100, 151));
/// ```
#[must_use]
pub fn r12_passes(cost_1: u64, cost_10: u64) -> bool {
    u128::from(cost_10) * 2 <= u128::from(cost_1) * 3
}

fn widen(size: usize) -> u128 {
    u128::try_from(size).unwrap_or(u128::MAX)
}

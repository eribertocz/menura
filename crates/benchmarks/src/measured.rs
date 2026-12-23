//! Makes each measured call of the sweep through one function, so that Callgrind counts the
//! instructions of each call alone in one run (R9).
//!
//! Callgrind collects only inside [`measured_call`] and writes a dump when it enters
//! [`measurement_boundary`], which runs after each measured call: the n-th dump holds the
//! instructions of the n-th call, and nothing else.
//!
//! Before each measured call, outside the collected region, one allocation of 64 KiB is made and
//! released (R9). A request that size makes the allocator consolidate the small blocks the
//! previous call freed, so the measured call pays for its own allocations only, not for the
//! clean-up of the call before it: without it, the first compilation after `load` is charged for
//! `load`'s freed memory, which grows with the model (#986).

/// The Callgrind function pattern of [`measured_call`], for `--toggle-collect`.
pub(crate) const MEASURED_PATTERN: &str = "*menura_benchmarks::measured::measured_call*";
/// The Callgrind function pattern of [`measurement_boundary`], for `--dump-before`.
pub(crate) const BOUNDARY_PATTERN: &str = "*menura_benchmarks::measured::measurement_boundary*";

/// The size of the allocation [`settle_heap`] makes and releases: 64 KiB (R9).
const SETTLE_BYTES: usize = 64 * 1024;

/// Makes `call` once as a measured call, after settling the heap, and returns its result.
pub(crate) fn measure<Value>(call: impl FnOnce() -> Value) -> Value {
    settle_heap();
    let value = measured_call(call);
    measurement_boundary();
    value
}

/// Allocates [`SETTLE_BYTES`] and releases them, outside the collected region (R9). Returns
/// the capacity it allocated.
#[inline(never)]
fn settle_heap() -> usize {
    let buffer = std::hint::black_box(Vec::<u8>::with_capacity(SETTLE_BYTES));
    buffer.capacity()
}

#[inline(never)]
fn measured_call<Value>(call: impl FnOnce() -> Value) -> Value {
    std::hint::black_box(call())
}

#[inline(never)]
fn measurement_boundary() {
    std::hint::black_box(());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r9_the_heap_is_settled_with_one_allocation_of_64_kib() {
        assert_eq!(SETTLE_BYTES, 65_536);
        assert!(settle_heap() >= SETTLE_BYTES);
    }

    #[test]
    fn r9_a_measured_call_returns_the_value_of_its_call() {
        assert_eq!(measure(|| 7), 7);
    }
}

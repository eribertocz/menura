//! Makes each measured call of the sweep through one function, so that Callgrind counts the
//! instructions of each call alone in one run (R9).
//!
//! Callgrind collects only inside [`measured_call`] and writes a dump when it enters
//! [`measurement_boundary`], which runs after each measured call: the n-th dump holds the
//! instructions of the n-th call, and nothing else.

/// The Callgrind function pattern of [`measured_call`], for `--toggle-collect`.
pub(crate) const MEASURED_PATTERN: &str = "*menura_benchmarks::measured::measured_call*";
/// The Callgrind function pattern of [`measurement_boundary`], for `--dump-before`.
pub(crate) const BOUNDARY_PATTERN: &str = "*menura_benchmarks::measured::measurement_boundary*";

/// Makes `call` once as a measured call and returns its result.
pub(crate) fn measure<Value>(call: impl FnOnce() -> Value) -> Value {
    let value = measured_call(call);
    measurement_boundary();
    value
}

#[inline(never)]
fn measured_call<Value>(call: impl FnOnce() -> Value) -> Value {
    std::hint::black_box(call())
}

#[inline(never)]
fn measurement_boundary() {
    std::hint::black_box(());
}

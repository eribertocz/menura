//! The determinism gate (PLN-2.4, P3): every conformance case compiled in two separate
//! processes, the second with the keys of every input document reordered with a fixed seed,
//! gives byte-identical plans and hashes (7.1a, Determinism). From 1.7.0 the same holds over
//! the failure corpus and the 256 input sets generated from seed `1` (T8, T9, T10).
//!
//! [`run_calls`] computes, through `core`, every wrapper call of the suite (plans, compile
//! errors, descriptions, explanations, integrity checks, audit records and the other
//! commands), after [`reorder_document`] when asked; the `determinism` binary runs it in two
//! child processes and [`compare_runs`] reports each call whose documents differ. What the
//! specification defines from the input text (location positions, the document order of
//! diagnostics and migration changes, the member order of the migrated model) is set aside by
//! [`equal_up_to_input_order`], and those calls are counted apart.

mod block;
mod document;
mod flow;
mod generated;
mod input_order;
mod permutation;
mod run;

pub use document::reorder_document;
pub use generated::{Generation, generated_calls};
pub use input_order::equal_up_to_input_order;
pub use permutation::{Permutation, SEED};
pub use run::{CallOutput, Comparison, RunDifference, RunOutputs, compare_runs, run_calls};

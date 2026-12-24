//! The reference evaluation of the visible rows V(D) (E4-6.2 to E4-6.6) over the generated rows,
//! for T6, and of the query over them, the oracle of the differential test (CS-4.7). It reads
//! only the generated input set and uses no code of the compiler's crates.

mod policies;
mod query;
mod truth;
mod visibility;

pub use policies::row_passes;
pub use query::{Evaluated, evaluate_query};
pub use truth::{Truth, compare, evaluate, in_list};
pub use visibility::{reduced_input_set, visible_rows};

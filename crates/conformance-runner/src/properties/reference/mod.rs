//! The reference evaluation of the visible rows V(D) (E4-6.2 to E4-6.6) over the generated rows,
//! for T6. It reads only the generated input set and uses no code of the compiler's crates.

mod policies;
mod truth;
mod visibility;

pub use policies::row_passes;
pub use truth::{Truth, compare, evaluate, in_list};
pub use visibility::{reduced_input_set, visible_rows};

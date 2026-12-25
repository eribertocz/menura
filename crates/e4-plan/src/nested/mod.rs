//! The plans of the blocks of a SQL-form query with nested queries (SQN-4): the nodes that
//! give a block its shape after the plan of its query, and the plan of a nested query read
//! where a `Scan` of its virtual dataset is read.

mod set_operation;
mod shape;
mod splice;
mod walk;
mod window_functions;

pub use set_operation::{SetOperationNode, set_operation};
pub use shape::{nested_limit, unaggregated, with_distinct, with_having, without_hidden};
pub use splice::{NestedRead, splice};
pub use window_functions::{WindowArgument, WindowRequest, window_functions};

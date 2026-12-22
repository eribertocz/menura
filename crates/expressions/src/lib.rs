//! Turns expression text into the normalized expression tree of the model (S10).
//!
//! [`parse`] reads `ANSI_SQL` expression text (E0F-2.1), accepts exactly the subset of
//! E0F-2.2 and returns the normalized tree of E0H-1.3; [`print()`] writes a tree back as
//! canonical text that parses to the same tree. [`typing::type_expression`] types a tree
//! (E0.f).
//!
//! ```
//! use menura_expressions::{parse, print};
//! let tree = parse("sum ( (orders.amount) )").unwrap();
//! assert_eq!(tree, parse("SUM(orders.amount)").unwrap());
//! assert_eq!(print(&tree), "SUM(orders.amount)");
//! ```

#![forbid(unsafe_code)]

mod error;
mod lexer;
mod parser;
mod pattern;
mod printer;
pub mod typing;
mod vocabulary;
mod windowed;
mod written_order;

pub use error::{ExpressionCode, ExpressionError, ExpressionErrorKind, Span};
pub use parser::{check_grammar, parse, parse_filter, parse_with_literal_spans};
pub use printer::print;
pub use windowed::{FilterExpression, WindowedCall};
pub use written_order::located_literals;

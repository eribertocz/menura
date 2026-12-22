//! Stage E0: loads and validates a semantic model.
//!
//! The crate exports only the stage function, [`load_model`], its result type,
//! [`LoadedModel`], and its error type, [`LoadRejection`] (S9), and the reading entry point of
//! `migrate`, [`read_model_tree`] (MIG-3.1); its substages E0.a to E0.h are private.

#![forbid(unsafe_code)]

mod cardinality;
mod classification;
mod columns;
mod expression_tree;
mod expressions;
mod extensions;
mod hashing;
mod internal_model;
mod names;
mod nodes;
mod outline;
mod pointer;
mod pointer_positions;
mod read;
mod references;
mod relationships;
mod stage;
mod structure;
mod typing;

pub use stage::{LoadRejection, LoadedModel, load_model, read_model_tree};

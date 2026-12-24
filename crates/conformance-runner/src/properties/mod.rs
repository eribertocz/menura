//! Property-based tests of the determinism and security principles (T4, T6 to T10): the
//! generator of T9 and its documents, the reference evaluation of V(D) that T6 compares with,
//! the property checks, and the failure corpus of T10; and the generated differential test of
//! CS-4.7 with its oracle.
//!
//! [`input`], [`random`], [`generate`](mod@generate), [`render`](mod@render) and
//! [`reference`](mod@reference) use no code of the compiler's crates (T6, T9): they depend on
//! the standard library and `serde` only.

#[cfg(feature = "duckdb")]
pub mod check;
pub mod corpus;
#[cfg(feature = "duckdb")]
pub mod differential_run;
pub mod generate;
pub mod input;
pub mod property;
pub mod random;
pub mod reference;
pub mod render;
#[cfg(feature = "duckdb")]
pub mod run;

pub use generate::generate;
pub use input::InputSet;
pub use render::{Documents, render};

#[cfg(test)]
mod tests {
    use std::path::{Path, PathBuf};

    /// T6, T9: the generator, its documents and the reference evaluation name no crate of the
    /// compiler.
    #[test]
    fn t6_the_generator_and_the_reference_evaluation_use_no_compiler_crate() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/properties");
        let mut files: Vec<PathBuf> = ["input.rs", "random.rs"]
            .iter()
            .map(|name| root.join(name))
            .collect();
        for folder in ["generate", "render", "reference"] {
            for entry in std::fs::read_dir(root.join(folder)).unwrap() {
                files.push(entry.unwrap().path());
            }
        }
        assert!(files.len() > 10);
        for file in files {
            let text = std::fs::read_to_string(&file).unwrap();
            assert!(!text.contains("menura_"), "{}", file.display());
            assert!(!text.contains("crate::database"), "{}", file.display());
        }
    }
}

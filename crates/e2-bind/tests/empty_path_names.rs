//! E2-3.5 and E1-3.1: a path entry whose dataset or relationship is written as an empty
//! delimited identifier names nothing, so it is `E_NAME_NOT_FOUND` at the path, with no
//! alternatives.

// `cfg(test)` marks the helpers as test code, where `expect` and `panic!` are allowed
// (clippy.toml).
#[cfg(test)]
mod support;

use menura_e2_bind::BindCode;
use menura_representations::query_tree::{QueryReference, QueryTreeParts, ReferencePart};

use support::diagnostic;
use support::query::{dimension, metric, parts, path_of, reference, tree};

const ANALYST: &[&str] = &["analyst"];
const PATH: &str = "/query/nonportable_extensions/0/data/paths/0";

/// The reference `""`: one delimited part with no text.
fn empty() -> QueryReference {
    parts(vec![ReferencePart::Delimited(String::new())])
}

/// The diagnostic of a query that follows the path from `from` to `CUSTOMERS` through
/// `relationship`.
fn path_diagnostic(
    from: QueryReference,
    relationship: QueryReference,
) -> (BindCode, String, usize) {
    let path = path_of(PATH, from, reference("customers"), vec![relationship]);
    let parts = QueryTreeParts {
        paths: vec![path],
        ..QueryTreeParts::default()
    };
    let query = tree(
        vec![dimension(0, "customers.region")],
        vec![metric(0, "revenue")],
        parts,
    );
    let found = diagnostic(&query, ANALYST);
    (
        found.code,
        found.location.pointer().to_owned(),
        found.alternatives.len(),
    )
}

#[test]
fn e2_3_5_an_empty_delimited_dataset_of_a_path_is_name_not_found() {
    assert_eq!(
        path_diagnostic(empty(), reference("orders_to_customers")),
        (BindCode::NameNotFound, PATH.to_owned(), 0)
    );
}

#[test]
fn e2_3_5_an_empty_delimited_relationship_of_a_path_is_name_not_found() {
    assert_eq!(
        path_diagnostic(reference("orders"), empty()),
        (BindCode::NameNotFound, PATH.to_owned(), 0)
    );
}

//! E4-6.12: only E4 builds row-policy nodes. The library code of E5 never calls their
//! constructors; it only moves a node E4 built onto a new input (`with_input`) or onto a
//! summary `Scan` with mapped fields (`mapped`, E5-3.5a).

#![cfg(test)]
#![expect(
    clippy::disallowed_methods,
    reason = "E4-6.12: the test reads the source files of e5-optimize; A2 allows I/O in the cli crate only"
)]

use std::fs;
use std::path::{Path, PathBuf};

/// The constructors of the row-policy nodes (E4-6.11).
const CONSTRUCTORS: [&str; 2] = ["RowPolicyOperation::new", "SemiJoinOperation::new"];

/// Whether `name` is a Rust library file: test files (`*_tests.rs`, `test_support.rs`) are
/// left out.
fn is_library_file(name: &str) -> bool {
    Path::new(name)
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case("rs"))
        && !name.ends_with("_tests.rs")
        && name != "test_support.rs"
}

/// Every Rust library file under `directory`, those under a `tests` directory left out.
fn library_files(directory: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        let name = path
            .file_name()
            .and_then(|name| name.to_str())
            .unwrap_or_default()
            .to_owned();
        if path.is_dir() {
            if name != "tests" {
                library_files(&path, found);
            }
        } else if is_library_file(&name) {
            found.push(path);
        }
    }
}

/// The text of `path` before its first `#[cfg(test)]` module.
fn library_text(path: &Path) -> String {
    let text = fs::read_to_string(path).unwrap();
    match text.find("#[cfg(test)]\nmod tests {") {
        Some(start) => text[..start].to_owned(),
        None => text,
    }
}

#[test]
fn e4_6_12_e5_never_builds_a_row_policy_node() {
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("../e5-optimize/src");
    let mut files = Vec::new();
    library_files(&source, &mut files);
    assert!(!files.is_empty());
    for file in files {
        let text = library_text(&file);
        for constructor in CONSTRUCTORS {
            assert!(
                !text.contains(constructor),
                "{} calls {constructor}",
                file.display()
            );
        }
    }
}

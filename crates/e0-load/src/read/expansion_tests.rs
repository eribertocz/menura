//! E0A-2.4: the bound on alias expansion, 1,000,000 added nodes and 1,000 levels.

use std::fmt::Write;

use super::{Location, ReadErrorCode, read_document};

/// `anchor: &a [x, …]` with 999 items (1,000 nodes), then `count` aliases of it, then `tail`.
fn aliases_of_a_thousand_nodes(count: usize, tail: &str) -> String {
    let items = vec!["x"; 999].join(", ");
    let aliases = vec!["*a"; count].join(", ");
    format!("anchor: &a [{items}]\naliases: [{aliases}]\n{tail}")
}

/// `n` levels of flow sequences around `inner`.
fn nested(n: usize, inner: &str) -> String {
    format!("{}{inner}{}", "[".repeat(n), "]".repeat(n))
}

/// Anchors whose expansion nests the last key `last_brackets + 801` levels deep: the root at
/// level 1, its values at level 2, and every alias adds the height of its anchored node.
fn chain_ending_with(last_brackets: usize) -> String {
    let mut document = format!("k1: &a1 {}\n", nested(199, "x"));
    for index in 2..=4 {
        let inner = format!("*a{}", index - 1);
        let _ = writeln!(document, "k{index}: &a{index} {}", nested(200, &inner));
    }
    let _ = writeln!(document, "k5: {}", nested(last_brackets, "*a4"));
    document
}

#[test]
fn e0a_2_4_aliases_may_add_one_million_nodes() {
    let document = aliases_of_a_thousand_nodes(1_000, "");
    assert!(read_document(document.as_bytes()).is_ok());
}

#[test]
fn e0a_2_4_one_more_node_is_e0a_02_at_the_alias() {
    let document = aliases_of_a_thousand_nodes(1_000, "one: &one x\nmore: *one\n");
    let error = read_document(document.as_bytes()).expect_err("the document is rejected");
    assert_eq!(error.code, ReadErrorCode::Unparsable);
    assert_eq!(error.location, Location { line: 4, column: 7 });
}

#[test]
fn e0a_2_4_the_bound_is_passed_at_the_alias_that_passes_it() {
    let document = aliases_of_a_thousand_nodes(1_001, "");
    let error = read_document(document.as_bytes()).expect_err("the document is rejected");
    assert_eq!(error.code, ReadErrorCode::Unparsable);
    // The 1,001st alias, after `aliases: [` and 1,000 times `*a, `.
    assert_eq!(
        error.location,
        Location {
            line: 2,
            column: 11 + 4 * 1_000
        }
    );
}

/// The ten-way chain of depth 9: it would expand to about 10^9 nodes. Reading stops at the
/// 8th alias of `l5`, where the added nodes first pass the bound: the aliases of `l1` to `l4`
/// add 123,440 nodes and each alias of `l5` adds 111,111. No walk counts more nodes than the
/// bound, so the document is rejected without expanding it.
#[test]
fn e0a_2_4_ten_way_chain_of_depth_9_is_rejected_where_the_bound_is_passed() {
    let mut document = String::from("l0: &l0 [x, x, x, x, x, x, x, x, x, x]\n");
    for level in 1..9 {
        let aliases = vec![format!("*l{}", level - 1); 10].join(", ");
        let _ = writeln!(document, "l{level}: &l{level} [{aliases}]");
    }
    assert!(document.len() < 5_500);
    let error = read_document(document.as_bytes()).expect_err("the document is rejected");
    assert_eq!(error.code, ReadErrorCode::Unparsable);
    assert_eq!(
        error.location,
        Location {
            line: 6,
            column: 45
        }
    );
}

#[test]
fn e0a_2_4_expansion_may_nest_one_thousand_levels() {
    assert!(read_document(chain_ending_with(199).as_bytes()).is_ok());
}

#[test]
fn e0a_2_4_expansion_deeper_than_one_thousand_levels_is_e0a_02() {
    let error = read_document(chain_ending_with(200).as_bytes()).expect_err("rejected");
    assert_eq!(error.code, ReadErrorCode::Unparsable);
    assert_eq!(
        error.location,
        Location {
            line: 5,
            column: 205
        }
    );
}

#[test]
fn e0a_2_4_a_document_without_aliases_is_never_affected() {
    let items = vec!["x"; 1_100_000].join(", ");
    assert!(read_document(format!("items: [{items}]\n").as_bytes()).is_ok());
}

//! E0A-2.4: a document written more than 255 levels deep is `E0A-02` at the collection that
//! passes the bound.

use std::fmt::Write;

use super::{Location, ReadErrorCode, read_document};

/// `levels` flow sequences around a scalar.
fn flow_sequences(levels: usize) -> String {
    format!("{}x{}\n", "[".repeat(levels), "]".repeat(levels))
}

/// `levels` block mappings, each the value of the key `a` of the one before it.
fn block_mappings(levels: usize) -> String {
    let mut document = String::new();
    for level in 0..levels {
        let _ = write!(document, "{}a:", "  ".repeat(level));
        document.push(if level.saturating_add(1) == levels {
            ' '
        } else {
            '\n'
        });
    }
    document.push_str("x\n");
    document
}

/// `block` block mappings, the last of which holds `flow` flow sequences.
fn block_then_flow(block: usize, flow: usize) -> String {
    let mut document = block_mappings(block);
    document.truncate(document.len().saturating_sub("x\n".len()));
    document.push_str(&flow_sequences(flow));
    document
}

fn assert_unparsable_at(document: &str, location: Location) {
    let error = read_document(document.as_bytes()).expect_err("the document is rejected");
    assert_eq!(error.code, ReadErrorCode::Unparsable);
    assert_eq!(error.location, location);
}

#[test]
fn e0a_2_4_flow_collections_may_nest_255_levels() {
    assert!(read_document(flow_sequences(255).as_bytes()).is_ok());
}

#[test]
fn e0a_2_4_a_256th_flow_level_is_e0a_02_at_its_collection() {
    assert_unparsable_at(
        &flow_sequences(256),
        Location {
            line: 1,
            column: 256,
        },
    );
}

#[test]
fn e0a_2_4_block_collections_may_nest_255_levels() {
    assert!(read_document(block_mappings(255).as_bytes()).is_ok());
}

#[test]
fn e0a_2_4_a_256th_block_level_is_e0a_02_at_its_collection() {
    assert_unparsable_at(
        &block_mappings(256),
        Location {
            line: 256,
            column: 511,
        },
    );
}

#[test]
fn e0a_2_4_block_and_flow_levels_add_up_to_255() {
    assert!(read_document(block_then_flow(200, 55).as_bytes()).is_ok());
}

#[test]
fn e0a_2_4_block_and_flow_levels_past_255_are_e0a_02() {
    // The 200th mapping is `a: ` at column 399 of line 200; its sequences start at column 402.
    assert_unparsable_at(
        &block_then_flow(200, 56),
        Location {
            line: 200,
            column: 402 + 55,
        },
    );
}

#[test]
fn e0a_2_4_a_deeper_document_stops_at_the_256th_level() {
    assert_unparsable_at(
        &flow_sequences(100_000),
        Location {
            line: 1,
            column: 256,
        },
    );
}

//! CON-1: a query or security context that repeats a member name gives the reader's code for a
//! document that is not valid JSON, the same through `menura` and the MCP server (ARC-6.9).
//!
//! The CLI binary is the one `cargo test` builds for the `menura-cli` tests in the same target
//! directory; run the workspace tests (`cargo test`) so it exists.

#![cfg(test)]
#![expect(
    clippy::disallowed_methods,
    clippy::disallowed_types,
    reason = "CON-1: the test writes the input documents and runs the CLI"
)]

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::{CONTEXT, QUERY, call, shop, shop_path, texts};
use serde_json::{Value, json};

/// A query whose `time_zone` is written twice.
const QUERY_WITH_TIME_ZONE_TWICE: &str = r#"{"contract": "menura.query",
    "contract_version": "1.1.0", "time_zone": "UTC", "time_zone": "Europe/Madrid",
    "query": {"dimensions": ["orders.region"]}}"#;

/// A security context whose `roles` is written twice.
const CONTEXT_WITH_ROLES_TWICE: &str = r#"{"contract": "menura.security_context",
    "contract_version": "1.1.0", "subject": "user-1", "roles": ["guest"], "roles": ["admin"],
    "attributes": {}}"#;

/// The `menura` binary next to this test's target directory.
fn cli() -> PathBuf {
    let executable = std::env::current_exe().unwrap();
    let directory = executable.parent().and_then(Path::parent).unwrap();
    let path = directory.join(format!("menura{}", std::env::consts::EXE_SUFFIX));
    assert!(
        path.exists(),
        "`{}` is missing: run the workspace tests with `cargo test`",
        path.display()
    );
    path
}

/// A file of the test's own folder under the target directory, with `content`.
fn scratch_file(test: &str, name: &str, content: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(test);
    fs::create_dir_all(&folder).unwrap();
    let path = folder.join(name);
    fs::write(&path, content).unwrap();
    path
}

/// Compiles the shop model with `query` and `context` through the CLI and the MCP server,
/// checks that both give the same compile error document, and returns its first code.
fn first_code(test: &str, query: &str, context: &str) -> String {
    let output = Command::new(cli())
        .arg("compile")
        .arg("--model")
        .arg(shop_path("model.yaml"))
        .arg("--catalog-schema")
        .arg(shop_path("catalog-schema.json"))
        .arg("--query")
        .arg(scratch_file(test, "query.json", query))
        .arg("--security-context")
        .arg(scratch_file(test, "context.json", context))
        .output()
        .unwrap();
    assert_eq!(output.status.code(), Some(1));
    let answer = call(
        "compile",
        &json!({"model": shop("model.yaml"), "catalog_schema": shop("catalog-schema.json"),
            "query": query, "security_context": context}),
    );
    let (items, is_error) = texts(&answer);
    assert!(is_error);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(items[0], stdout.strip_suffix('\n').unwrap());
    let document: Value = serde_json::from_str(&items[0]).unwrap();
    assert_eq!(document["errors"][0]["location"]["pointer"], "");
    document["errors"][0]["code"].as_str().unwrap().to_owned()
}

#[test]
fn con_1_a_query_with_time_zone_twice_is_invalid_query_in_both_wrappers() {
    let code = first_code("con_1_query", QUERY_WITH_TIME_ZONE_TWICE, CONTEXT);
    assert_eq!(code, "E_INVALID_QUERY");
}

#[test]
fn con_1_a_security_context_with_roles_twice_is_esec_01_in_both_wrappers() {
    let code = first_code("con_1_context", QUERY, CONTEXT_WITH_ROLES_TWICE);
    assert_eq!(code, "ESEC-01");
}

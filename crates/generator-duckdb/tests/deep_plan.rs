//! A plan at the deepest level the specification admits is written without exhausting the
//! thread stack: the walks of E6 are iterative (THR-4.1).

// `cfg(test)` marks the helpers as test code, where `expect` and `panic!` are allowed
// (clippy.toml).
#[cfg(test)]
mod support;

use support::{filter, from_query, generate, query, scan};

/// The deepest plan the test writes: one `Filter` per level over a `Scan`, the expression
/// depth bound of E0F-2.2 (THR-4.2).
const DEPTH: usize = 256;

/// A thread stack too small for a walk that recursed once per plan level.
const SMALL_STACK: usize = 256 * 1024;

#[test]
fn thr_4_1_a_plan_at_the_deepest_level_is_written_on_a_small_stack() {
    let worker = std::thread::Builder::new()
        .stack_size(SMALL_STACK)
        .spawn(|| {
            let mut plan = scan("ORDERS", &["REGION"]);
            for index in 0..DEPTH {
                plan = filter(
                    plan,
                    "REGION IS NOT NULL",
                    from_query(&format!("/query/filters/{index}")),
                );
            }
            let generated = generate(&plan, &query(&["REGION"], &[])).expect("SQL");
            generated.sql.matches(" AS (\n").count()
        })
        .expect("a thread");
    assert_eq!(worker.join().expect("no abort"), DEPTH + 1);
}

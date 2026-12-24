//! A plan at the deepest level the specification admits is written without exhausting the
//! thread stack: the walks of E6 are iterative (THR-4.1).

// `cfg(test)` marks the helpers as test code, where `expect` and `panic!` are allowed
// (clippy.toml).
#[cfg(test)]
mod support;

use menura_contracts::types::common::LogicalType;
use support::{
    column, from_query, generate, home_scan, joined_scan, left_join, named, project, query,
};

/// The datasets of the chain of the R8 model M(10): ten times the 196 of the R1 model, each
/// joined to the one before it, as `q16_chain_end` reads them.
const CHAIN_DATASETS: usize = 1_960;

/// The thread stack of the test: too small for a walk that recursed once per plan level.
const SMALL_STACK: usize = 512 * 1024;

#[test]
fn thr_4_1_the_plan_of_the_m10_join_chain_is_written_on_a_small_stack() {
    let worker = std::thread::Builder::new()
        .stack_size(SMALL_STACK)
        .spawn(|| {
            let mut plan = home_scan("ORDERS", &["REGION"]);
            let mut key = "REGION".to_owned();
            for link in 0..CHAIN_DATASETS {
                let prefix = format!("CHAIN_{link}.");
                let right_key = format!("{prefix}REGION");
                plan = left_join(
                    plan,
                    joined_scan("ORDERS", &prefix, &["REGION"]),
                    &format!("CHAIN_{link}"),
                    &[(&key, &right_key)],
                );
                key = right_key;
            }
            let plan = project(
                plan,
                vec![named("REGION", "REGION")],
                vec![column("REGION", LogicalType::Text, true)],
                from_query("/query/dimensions/0"),
            );
            let generated = generate(&plan, &query(&["REGION"], &[])).expect("SQL");
            generated.sql.matches("LEFT JOIN").count()
        })
        .expect("a thread");
    assert_eq!(worker.join().expect("no abort"), CHAIN_DATASETS);
}

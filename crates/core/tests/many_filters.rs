//! A query with many extension filters compiles without aborting (PLN-5.1a).

mod support;

use menura_core::CompileResult;
use support::{analyst, compile_default, handle, query};

/// The number of filters of the query: far more than any recursion over their conjunction
/// could walk on a 2 MiB stack.
const FILTER_COUNT: usize = 100_000;

/// The stack of the compiling thread: the default stack of a spawned Rust thread.
const STACK_SIZE: usize = 2 * 1024 * 1024;

/// The query of `total_amount` by `orders.region` with `count` extension filters
/// `orders.amount > <index>`.
fn amount_with_filters(count: usize) -> String {
    let filters: Vec<String> = (0..count)
        .map(|index| format!("\"orders.amount > {index}\""))
        .collect();
    query(&format!(
        r#"{{"dimensions": ["orders.region"], "metrics": ["total_amount"],
            "nonportable_extensions": [{{"vendor_name": "MENURA",
              "data": {{"namespace": "menura", "version": 1,
                "filters": [{}]}}}}]}}"#,
        filters.join(", ")
    ))
}

#[test]
fn pln_5_1a_many_extension_filters_compile_without_aborting() {
    let query = amount_with_filters(FILTER_COUNT);
    let result = std::thread::Builder::new()
        .stack_size(STACK_SIZE)
        .spawn(move || compile_default(&handle(), &query, &analyst()))
        .unwrap()
        .join()
        .unwrap();
    let CompileResult::Plan(plan) = result else {
        panic!("expected a compiled plan, got {result:?}");
    };
    let conjunctions = plan.sql.matches(" AND ").count();
    assert!(conjunctions >= FILTER_COUNT - 1, "{conjunctions}");
}

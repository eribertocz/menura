# Development recipes. CI runs the same commands (spec/09-continuous-integration.md CI-1).

# Check formatting.
fmt:
    cargo fmt --check

# Run clippy with every warning denied.
lint:
    cargo clippy --locked --all-targets -- -D warnings

# Run every test.
test:
    cargo test --locked

# Check dependencies: allowlist, banned crates, licenses, sources and advisories.
deny:
    cargo deny --locked check

# Run the conformance suite, optionally for one area (CS-4.1).
conformance area="":
    cargo run --locked --quiet -p menura-conformance-runner -- conformance "{{area}}"

# Run every plan case on the ClickHouse server at `url`, `http://host:port` (E6-7.10).
conformance-clickhouse url="http://localhost:8123":
    cargo run --locked --quiet -p menura-conformance-runner --bin conformance-clickhouse -- conformance "{{url}}" target/conformance-clickhouse.json

# List rule IDs without a conformance case, CI check or review item (T1); fails only for the
# files of spec/coverage-scope.txt (CS-2.6). Requires PyYAML.
rule-coverage:
    python3 scripts/ci/check_rule_coverage.py

# Regenerate the golden files of the named cases only; refused in CI (CS-2.10a).
regenerate +cases:
    cargo run --locked --quiet -p menura-conformance-runner -- conformance --regenerate {{cases}}

# Run the property tests T6 and T7: replay the failure corpus, then `count` input sets generated
# from `seed` (T9, T10, CI-7.1). Prints the seed and input-set index of each failure.
properties seed="1" count="256":
    cargo run --locked --quiet --release -p menura-conformance-runner --bin properties -- conformance --seed {{seed}} --count {{count}}

# Write the documents and `input.json` of input set `index` of `seed` to `directory` (T9, T10).
property-input seed index directory:
    cargo run --locked --quiet --release -p menura-conformance-runner --bin properties -- conformance --write {{seed}} {{index}} {{directory}}

# Fuzz `target` (model, catalog, security-context, query-json, query-sql) from its seeds alone,
# with libFuzzer `-seed` `seed` and the fixed runs of the scheduled run: reproduces any run of
# `generated-inputs` (T11, CI-7.4). Needs the pinned nightly toolchain and cargo-fuzz (T17).
fuzz target seed:
    python3 -I scripts/ci/generated_inputs.py fuzz {{target}} {{seed}}

# Run every fuzz target's function once over its seeds and regressions, on the stable toolchain
# and without libFuzzer (T12, CI-7.1).
fuzz-replay:
    cargo run --locked --quiet -p menura-conformance-runner --bin fuzz-seeds -- conformance target/fuzz-seeds
    for target in model catalog security-context query-json query-sql; do cargo run --locked --quiet --release --manifest-path fuzz/Cargo.toml --bin replay -- "$target" "target/fuzz-seeds/$target" "fuzz/regressions/$target" || exit 1; done

"""File length check (Q5): no Rust source file of the workspace is longer than 400 lines.

A file over the target is allowed only when it is listed in ALLOWED with the line count it had
when it was listed and the reason. The list may only shrink: a listed file that grows past its
count, falls to the target or below, or no longer exists fails the check until its entry is
lowered or removed. Only test files (in a `tests/` directory, or named `tests.rs` or
`*_tests.rs`) and files of the `conformance-runner` tool may be listed; a compiler source file
over the target is split.

Usage: python3 scripts/ci/check_file_length.py
"""
import pathlib
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent.parent
CRATES = "crates"
TARGET_LINES = 400
TOOL_DIRECTORY = "crates/conformance-runner/"

# Files over the target: path -> (line count when listed, reason). Lower a count when the file
# shrinks and remove the entry when it reaches the target; never raise a count or add a compiler
# source file.
ALLOWED = {
    "crates/cli/tests/commands.rs": (424, "test file: the tests of every CLI command (ARC-5.4)"),
    "crates/conformance-runner/src/clickhouse/tables.rs": (472, "conformance tool: loads the data of a case into its ClickHouse session (E6-7.10)"),
    "crates/conformance-runner/src/expectation_rules.rs": (419, "conformance tool: the rules on which outcomes allow which expectations (CS-2)"),
    "crates/conformance-runner/src/query_part.rs": (507, "conformance tool: the query part of a case (CS-2.8)"),
    "crates/conformance-runner/src/runner.rs": (415, "conformance tool: finds and runs the cases (CS-1, CS-4.1, CS-4.2)"),
    "crates/contracts/tests/documents.rs": (454, "test file: the contract document tests (CON-0, CON-1, PLN-5, DSC-2)"),
    "crates/core/tests/dependencies.rs": (558, "test file: the model-dependency document and model diff tests (DEP-1 to DEP-4)"),
    "crates/core/tests/diff_stable_ids.rs": (505, "test file: the model diff tests with stable ids (SID-2, SID-3, SID-5)"),
    "crates/e0-load/src/read/tests.rs": (463, "test file: the tests of reading the model document (E0A-2)"),
    "crates/e0-load/src/structure/tests.rs": (435, "test file: the tests of validating the structure (E0B)"),
    "crates/e2-bind/tests/authorization.rs": (417, "test file: the authorization tests (E2-4, PLN-5.2)"),
    "crates/e2-bind/tests/resolution.rs": (402, "test file: the resolution tests (E2-1 to E2-3)"),
    "crates/e4-plan/tests/derived.rs": (439, "test file: the derived metric tests (DER-4)"),
    "crates/e4-plan/tests/support/mod.rs": (443, "test file: the model, queries and branches shared by the E4 tests"),
    "crates/e5-optimize/src/inner_joins_tests.rs": (412, "test file: the inner-join rewrite tests (E5-3.3)"),
    "crates/e5-optimize/src/rewrites/deduplication_tests.rs": (431, "test file: the deduplication rewrite tests (E5-3.2)"),
    "crates/e5-optimize/src/rewrites/merge_scans_tests.rs": (564, "test file: the branch merge tests (E5-3.4)"),
    "crates/e5-optimize/src/rewrites/unused_joins_tests.rs": (478, "test file: the unused join removal tests (E5-3.1)"),
    "crates/generator-clickhouse/tests/clickhouse_rules.rs": (440, "test file: the ClickHouse rule tests (E6-7)"),
    "crates/generator-clickhouse/tests/support/mod.rs": (403, "test file: the hand-built E6 inputs shared by the ClickHouse tests"),
    "crates/generator-duckdb/tests/snapshot_time.rs": (421, "test file: the Snapshot tests across a time over (issue #358)"),
    "crates/representations/src/logical_plan/tests.rs": (431, "test file: the logical plan tests (E4-3)"),
}


def is_test_file(path):
    """True for a file in a `tests/` directory, or named `tests.rs` or `*_tests.rs`."""
    name = path.rsplit("/", 1)[-1]
    return "/tests/" in f"/{path}" or name == "tests.rs" or name.endswith("_tests.rs")


def line_counts(root):
    """{path relative to root: line count} for every Rust file under the crates directory."""
    counts = {}
    for path in sorted((root / CRATES).rglob("*.rs")):
        relative = path.relative_to(root).as_posix()
        if "/target/" not in f"/{relative}":
            counts[relative] = len(path.read_text(encoding="utf-8").splitlines())
    return counts


def allowed_problems(allowed):
    """Every entry of the allowlist that may not be listed: neither a test file nor a tool file."""
    return [
        f"{path}: only test files and conformance-runner files may be allowed over {TARGET_LINES} lines"
        for path in sorted(allowed)
        if not is_test_file(path) and not path.startswith(TOOL_DIRECTORY)
    ]


def find_problems(counts, allowed):
    """Every file over the target that is not allowed, and every allowlist entry to lower or remove."""
    problems = allowed_problems(allowed)
    for path, lines in sorted(counts.items()):
        if lines > TARGET_LINES and path not in allowed:
            problems.append(f"{path}: {lines} lines, over the target of {TARGET_LINES} (Q5): split it")
    for path, (ceiling, _) in sorted(allowed.items()):
        lines = counts.get(path)
        if lines is None:
            problems.append(f"{path}: listed but missing: remove its entry")
        elif lines <= TARGET_LINES:
            problems.append(f"{path}: {lines} lines, within the target: remove its entry")
        elif lines > ceiling:
            problems.append(f"{path}: {lines} lines, more than the {ceiling} it is allowed: split it")
        elif lines < ceiling:
            problems.append(f"{path}: {lines} lines, fewer than the {ceiling} listed: lower its entry")
    return problems


def main():
    problems = find_problems(line_counts(ROOT), ALLOWED)
    for problem in problems:
        print(f"::error title=file-length::{problem}")
    print(f"{len(problems)} file length problem(s).")
    return 1 if problems else 0


if __name__ == "__main__":
    sys.exit(main())

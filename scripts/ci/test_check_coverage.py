"""Unit tests of the coverage check and of the security scope (spec/09-continuous-integration.md
CI-7.2 `coverage`; T13, T14 of spec/05-engineering-standards.md).

Run: python3 -m unittest discover -s scripts/ci -p 'test_check_coverage.py'

The coverage fixture has the shape `cargo llvm-cov report --branch --json` writes: one file entry
per source file, with a `summary` of lines and branches and one array per branch region whose
fifth and sixth members count the times it was taken and not taken.
"""
import decimal
import json
import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import check_coverage  # noqa: E402
import security_scope  # noqa: E402

NAMES = {"security": "menura-security", "core": "menura-core", "benchmarks": "menura-benchmarks"}


def file_entry(path, lines, branches=(0, 0), branch_regions=()):
    """One file of a coverage export: lines and branches as (covered, count)."""
    return {
        "filename": path,
        "summary": {
            "lines": {"covered": lines[0], "count": lines[1]},
            "branches": {"covered": branches[0], "count": branches[1]},
        },
        "branches": [list(region) for region in branch_regions],
    }


def floors(values, base=None):
    """The `coverage` floors of a file, in tenths, as `read_floors` returns them."""
    del base
    return {crate: {"line": line, "branch": branch} for crate, (line, branch) in values.items()}


class TenthsTest(unittest.TestCase):
    def test_t13_a_value_is_truncated_to_one_decimal(self):
        self.assertEqual(check_coverage.tenths(2, 3), 666)
        self.assertEqual(check_coverage.percent(666), decimal.Decimal("66.6"))

    def test_t13_nothing_to_cover_counts_as_full(self):
        self.assertEqual(check_coverage.tenths(0, 0), 1000)


class MeasuredTest(unittest.TestCase):
    def test_t13_a_crate_sums_its_files_and_unmeasured_crates_are_left_out(self):
        files = {
            "crates/security/src/a.rs": file_entry("a", (9, 10), (1, 2)),
            "crates/security/src/b.rs": file_entry("b", (1, 10), (1, 2)),
            "crates/benchmarks/src/c.rs": file_entry("c", (0, 10)),
            "other/d.rs": file_entry("d", (0, 10)),
        }
        measures = check_coverage.measured(files, NAMES)
        self.assertEqual(measures["menura-security"], {"line": 500, "branch": 500})
        self.assertEqual(measures["menura-core"], {"line": 1000, "branch": 1000})
        self.assertNotIn("menura-benchmarks", measures)


class FloorFailuresTest(unittest.TestCase):
    def test_t13_a_crate_below_a_floor_fails(self):
        messages = check_coverage.floor_failures(
            {"menura-core": {"line": 900, "branch": 800}}, floors({"menura-core": (900, 801)}), {}
        )
        self.assertEqual(len(messages), 1)
        self.assertIn("branch coverage 80.0 % is below its floor 80.1 %", messages[0])

    def test_t13_a_crate_without_an_entry_fails(self):
        messages = check_coverage.floor_failures({"menura-core": {"line": 1, "branch": 1}}, {}, {})
        self.assertEqual(messages, ["`menura-core` has no entry in quality-floors.json"])

    def test_t13_a_lowered_floor_fails(self):
        measures = {"menura-core": {"line": 900, "branch": 900}}
        messages = check_coverage.floor_failures(
            measures, floors({"menura-core": (800, 900)}), floors({"menura-core": (850, 900)})
        )
        self.assertEqual(messages, ["`menura-core` line floor is lowered from 85.0 % to 80.0 %"])

    def test_t13_removing_the_entry_of_an_existing_crate_fails(self):
        measures = {"menura-core": {"line": 900, "branch": 900}}
        base = floors({"menura-core": (800, 800), "menura-gone": (10, 10)})
        messages = check_coverage.floor_failures(measures, floors({}), base)
        self.assertIn("the entry of `menura-core` of the base commit's quality-floors.json is removed", messages)
        self.assertFalse(any("menura-gone" in message for message in messages))

    def test_t13_a_floor_raised_above_the_measured_value_fails(self):
        measures = {"menura-core": {"line": 900, "branch": 900}}
        messages = check_coverage.floor_failures(
            measures, floors({"menura-core": (901, 900)}), floors({"menura-core": (800, 800)})
        )
        self.assertEqual(len(messages), 1)

    def test_t13_floors_at_or_below_the_measured_values_pass(self):
        measures = {"menura-core": {"line": 900, "branch": 900}}
        self.assertEqual(
            check_coverage.floor_failures(measures, floors({"menura-core": (900, 850)}), floors({"menura-core": (900, 800)})),
            [],
        )


class MutationFailuresTest(unittest.TestCase):
    def test_t15_a_lowered_mutation_floor_fails(self):
        messages = check_coverage.mutation_failures(
            {"mutation": decimal.Decimal("50.0")}, {"mutation": decimal.Decimal("91.9")}
        )
        self.assertEqual(messages, ["the `mutation` floor is lowered from 91.9 % to 50.0 %"])

    def test_t15_a_removed_mutation_floor_fails(self):
        messages = check_coverage.mutation_failures({}, {"mutation": decimal.Decimal("91.9")})
        self.assertEqual(messages, ["the `mutation` floor of the base commit's quality-floors.json is removed"])

    def test_t15_a_kept_or_raised_mutation_floor_passes(self):
        base = {"mutation": decimal.Decimal("91.9")}
        self.assertEqual(check_coverage.mutation_failures({"mutation": decimal.Decimal("91.9")}, base), [])
        self.assertEqual(check_coverage.mutation_failures({"mutation": decimal.Decimal("92.0")}, base), [])

    def test_t15_a_base_without_a_mutation_floor_sets_no_limit(self):
        self.assertEqual(check_coverage.mutation_failures({}, {}), [])


class RaisableTest(unittest.TestCase):
    def test_t13_a_value_one_point_above_its_floor_is_reported(self):
        measures = {"menura-core": {"line": 910, "branch": 909}}
        messages = check_coverage.raisable(measures, floors({"menura-core": (900, 900)}))
        self.assertEqual(len(messages), 1)
        self.assertIn("line coverage 91.0 %", messages[0])


class ReadFloorsTest(unittest.TestCase):
    def test_t13_floors_are_read_in_tenths(self):
        text = '{"coverage": {"menura-core": {"line": 91.3, "branch": 100}}, "mutation": 80.0}'
        parsed, _ = check_coverage.read_floors(text, "floors")
        self.assertEqual(parsed, {"menura-core": {"line": 913, "branch": 1000}})

    def test_t13_a_floor_with_two_decimals_is_refused(self):
        with self.assertRaises(check_coverage.CoverageError):
            check_coverage.read_floors('{"coverage": {"menura-core": {"line": 91.25, "branch": 1}}}', "floors")

    def test_t13_a_floor_needs_both_kinds(self):
        with self.assertRaises(check_coverage.CoverageError):
            check_coverage.read_floors('{"coverage": {"menura-core": {"line": 91.2}}}', "floors")


class ScopeFailuresTest(unittest.TestCase):
    SOURCE = "//! Doc.\n\nfn first() {\n    if a {}\n}\n\npub(crate) fn second() {\n    if b {}\n}\n"

    def files(self):
        regions = [(4, 5, 4, 6, 1, 0, 0, 0, 4), (8, 5, 8, 6, 2, 3, 0, 0, 4)]
        return {"crates/security/src/x.rs": file_entry("x", (1, 1), (1, 2), regions)}

    def test_t14_an_uncovered_branch_names_its_function(self):
        messages = check_coverage.scope_failures(self.files(), ["crates/security/src/x.rs"], set(), lambda _: self.SOURCE)
        self.assertEqual(messages, ["`crates/security/src/x.rs` `first` has an uncovered branch on line 4"])

    def test_t14_an_exempted_function_passes(self):
        exemptions = {("crates/security/src/x.rs", "first")}
        self.assertEqual(
            check_coverage.scope_failures(self.files(), ["crates/security/src/x.rs"], exemptions, lambda _: self.SOURCE),
            [],
        )

    def test_t14_an_exemption_outside_the_scope_fails(self):
        exemptions = {("crates/core/src/y.rs", "first")}
        messages = check_coverage.scope_failures({}, [], exemptions, lambda _: "")
        self.assertEqual(len(messages), 1)

    def test_t14_a_file_of_the_scope_without_code_passes(self):
        self.assertEqual(check_coverage.scope_failures({}, ["crates/security/src/x.rs"], set(), lambda _: ""), [])

    def test_t14_the_counts_of_a_branch_repeated_by_several_binaries_are_added(self):
        regions = [(4, 5, 4, 6, 3, 0, 0, 0, 4), (4, 5, 4, 6, 0, 2, 0, 0, 4)]
        files = {"crates/security/src/x.rs": file_entry("x", (1, 1), (2, 2), regions)}
        self.assertEqual(
            check_coverage.scope_failures(files, ["crates/security/src/x.rs"], set(), lambda _: self.SOURCE), []
        )

    def test_t14_an_exemption_needs_a_reason(self):
        with self.assertRaises(check_coverage.CoverageError):
            check_coverage.read_exemptions({"branch_exemptions": [{"file": "f", "function": "g", "reason": " "}]})


class MeasureTest(unittest.TestCase):
    def test_t13_measure_writes_one_decimal_floors_and_keeps_the_rest(self):
        document = {"coverage": {}, "branch_exemptions": [], "mutation": decimal.Decimal("75.5")}
        text = check_coverage.encode(
            check_coverage.floors_document({"menura-core": {"line": 913, "branch": 1000}}, document)
        )
        self.assertEqual(
            json.loads(text),
            {"coverage": {"menura-core": {"line": 91.3, "branch": 100.0}}, "branch_exemptions": [], "mutation": 75.5},
        )
        self.assertTrue(text.endswith("}\n"))


class SecurityScopeTest(unittest.TestCase):
    def test_t14_the_first_doc_comment_is_the_first_run_of_doc_lines(self):
        text = "\n//! Policies (E4-6.1).\n//! More.\n\n//! Not first (E2-4.1).\nfn f() {}\n"
        self.assertEqual(security_scope.first_doc_comment(text), " Policies (E4-6.1).\n More.")

    def test_t14_a_file_that_starts_with_code_has_no_first_doc_comment(self):
        self.assertEqual(security_scope.first_doc_comment("use x;\n//! E4-6.\n"), "")

    def test_t14_a_rule_of_the_section_is_cited_and_a_longer_section_is_not(self):
        self.assertTrue(security_scope.cites_section("see E4-6.3", "E4-6"))
        self.assertTrue(security_scope.cites_section("(E4-6)", "E4-6"))
        self.assertFalse(security_scope.cites_section("see E4-60", "E4-6"))
        self.assertFalse(security_scope.cites_section("see XE4-6.1", "E4-6"))

    def test_t14_the_scope_is_the_security_crate_and_citing_files(self):
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            for path, text in {
                "crates/security/src/lib.rs": "//! Security.\n",
                "crates/security/src/deep/x.rs": "fn f() {}\n",
                "crates/e4-plan/src/policy.rs": "//! Row policies (E4-6.1).\n",
                "crates/e4-plan/src/other.rs": "//! Plan (E4-5.1); see E4-6.1 below.\n",
                "crates/e4-plan/src/late.rs": "use x;\n//! E4-6.1\n",
                "crates/e2-bind/src/bind.rs": "//! Authorization (E2-4.2).\n",
                "crates/e2-bind/src/names.rs": "//! Names (E2-3.1).\n",
            }.items():
                (root / path).parent.mkdir(parents=True, exist_ok=True)
                (root / path).write_text(text, encoding="utf-8")
            self.assertEqual(
                security_scope.security_scope(root),
                [
                    "crates/e2-bind/src/bind.rs",
                    "crates/e4-plan/src/other.rs",
                    "crates/e4-plan/src/policy.rs",
                    "crates/security/src/deep/x.rs",
                    "crates/security/src/lib.rs",
                ],
            )


if __name__ == "__main__":
    unittest.main()

"""Unit tests of the rule coverage check. Run: python3 -m unittest discover -s scripts/ci -p 'test_rule_coverage.py'"""
import pathlib
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import check_rule_coverage  # noqa: E402

INDEX = """\
| File | Line | Kind | Entry |
|---|---|---|---|
| [a.md](a.md#L1) | 1 | section | 1. Title |
| [a.md](a.md#L5) | 5 | rule | E3-3.2 |
| [a.md](a.md#L6) | 6 | rule | CAT-7.2 |
| [b/c.md](b/c.md#L7) | 7 | rule | T1 |
| [b/c.md](b/c.md#L8) | 8 | rule | CS-4.2 |
| [b/c.md](b/c.md#L9) | 9 | rule | ZZ-1 |
"""

# The prefix lists of spec/README.md Conventions, as written there (CS-2.6d).
README = """\
# Specification

## Conventions

- **Behavioral rules** (prefixes of stages, contracts and extensions: `E0…E6`, each with its sub-stages \
written with one capital letter after the digit (`E0A`…`E0H`), `VS`, `STG`, `CAT`, `QRY`, \
`SEC`, `PLN`, `DSC`, `CHK`, `MDL`, `CON`, `ADD`, `POP`, `DER`, `CTX`, `WIN`, `RNK`, `SQJ`, `SID`, `BIZ`, \
`SCY`, `SUM`, `EXT`, `OSS-2`, `OSS-5`, `DEV`, `ARC-5`, `ARC-6`, `PLT`, `VAL`, `MIG`, `DEP`, `EXE`) \
each need at least one conformance case or test (CS-2.6a), unless CS-2.6b exempts them. \
**Process rules** (`P`, `A`, `S`, `Q`, `T`, `R`, `WF`, `CS`, `CI`, `THR`, `OSS-1`, `OSS-3`, `OSS-4`) \
each need a named CI check or a review item in the `review-pr` skill. Backlog items (`F`) are not rules.
"""
CLASSES = check_rule_coverage.read_rule_classes(README)


def classified_rules():
    """The rules of INDEX without `ZZ-1`, whose prefix no list names (CS-2.6d)."""
    return [entry for entry in check_rule_coverage.index_rules(INDEX) if entry[1] != "ZZ-1"]


def classify(rule):
    """The class of `rule` under the prefix lists of README."""
    return check_rule_coverage.classify(rule, CLASSES)


class RuleCoverageTest(unittest.TestCase):
    """T1, CS-2.6, CS-2.6a, CS-2.6b, CS-2.6d."""

    def test_t1_reads_rule_rows_of_the_index_only_with_their_file(self):
        self.assertEqual(
            check_rule_coverage.index_rules(INDEX),
            [
                ("spec/a.md", "E3-3.2"),
                ("spec/a.md", "CAT-7.2"),
                ("spec/b/c.md", "T1"),
                ("spec/b/c.md", "CS-4.2"),
                ("spec/b/c.md", "ZZ-1"),
            ],
        )

    def test_t1_classifies_by_the_prefixes_of_the_conventions(self):
        self.assertEqual(classify("E0A-2.1"), "behavioral")
        self.assertEqual(classify("OSS-2.4"), "behavioral")
        self.assertEqual(classify("ARC-5.1"), "behavioral")
        self.assertEqual(classify("DEV-3"), "behavioral")
        self.assertEqual(classify("OSS-4.6"), "process")
        self.assertEqual(classify("WF-6.3"), "process")
        self.assertEqual(classify("P10"), "process")
        self.assertEqual(classify("F28"), "backlog")
        self.assertEqual(classify("ZZ-1"), "unclassified")

    def test_t1_behavioral_rule_is_covered_by_a_case_only(self):
        cases = check_rule_coverage.cited_in_cases(["id: a\nrules: [CAT-7.2.4]\n"])
        rules = [("spec/a.md", "E3-3.2"), ("spec/a.md", "CAT-7.2")]
        findings = check_rule_coverage.uncovered(rules, CLASSES, cases, {"E3-3.2"})
        self.assertEqual(findings, [("behavioral", "E3-3.2")])

    def test_t1_process_rule_is_covered_by_a_ci_check_or_review_item(self):
        process = check_rule_coverage.cited_in_text("run: just conformance  # T1–T4, CS-4.2")
        self.assertTrue({"T1", "T2", "T3", "T4", "CS-4.2"} <= process)
        rules = [("spec/a.md", "T1"), ("spec/a.md", "CS-4.2"), ("spec/a.md", "CS-4.3")]
        findings = check_rule_coverage.uncovered(rules, CLASSES, {"CS-4.3"}, process)
        self.assertEqual(findings, [("process", "CS-4.3")])

    def test_t1_unclassified_prefix_is_reported(self):
        findings = check_rule_coverage.uncovered([("spec/a.md", "ZZ-1")], CLASSES, set(), set())
        self.assertEqual(findings, [("unclassified", "ZZ-1")])

    def test_t1_item_citation_does_not_cover_a_sibling(self):
        self.assertFalse(check_rule_coverage.is_covered("CS-2.1", {"CS-2.10"}))

    def test_cs_2_6_reads_scope_entries_without_comments_or_blanks(self):
        text = "# Coverage scope.\n\nspec/a.md\n  spec/b/c.md  \n# spec/d.md\n"
        self.assertEqual(
            check_rule_coverage.scope_files(text), [("spec/a.md", None), ("spec/b/c.md", None)]
        )

    def test_cs_2_6_reads_rule_level_entries_separated_by_whitespace(self):
        text = "spec/b/c.md T1\tCS-4.2   ZZ-1\n"
        self.assertEqual(
            check_rule_coverage.scope_files(text), [("spec/b/c.md", ("T1", "CS-4.2", "ZZ-1"))]
        )

    def test_cs_2_6_whole_file_entry_puts_every_rule_of_the_file_in_scope(self):
        rules = check_rule_coverage.index_rules(INDEX)
        findings = check_rule_coverage.uncovered(rules, CLASSES, set(), set())
        blocking = check_rule_coverage.blocking(findings, rules, [("spec/b/c.md", None)])
        self.assertEqual(
            blocking, [("process", "T1"), ("process", "CS-4.2"), ("unclassified", "ZZ-1")]
        )

    def test_cs_2_6_rule_level_entry_puts_only_its_rules_in_scope(self):
        rules = classified_rules()
        findings = check_rule_coverage.uncovered(rules, CLASSES, set(), set())
        blocking = check_rule_coverage.blocking(findings, rules, [("spec/b/c.md", ("CS-4.2",))])
        self.assertEqual(blocking, [("process", "CS-4.2")])

    def test_cs_2_6_scope_rule_ids_count_whole_file_and_rule_level_entries(self):
        rules = check_rule_coverage.index_rules(INDEX)
        scope = [("spec/a.md", None), ("spec/b/c.md", ("T1",)), ("spec/b/c.md", ("T1", "ZZ-1"))]
        self.assertEqual(
            check_rule_coverage.scope_rules(scope, rules), {"E3-3.2", "CAT-7.2", "T1", "ZZ-1"}
        )

    def test_cs_2_6_empty_scope_blocks_nothing(self):
        rules = classified_rules()
        findings = check_rule_coverage.uncovered(rules, CLASSES, set(), set())
        self.assertEqual(check_rule_coverage.blocking(findings, rules, []), [])

    def test_cs_2_6_scope_entry_without_index_file_is_reported(self):
        rules = check_rule_coverage.index_rules(INDEX)
        scope = [("spec/a.md", None), ("a.md", None), ("spec/x.md", ("T1",))]
        unknown = check_rule_coverage.unknown_scope_files(scope, rules)
        self.assertEqual(unknown, ["a.md", "spec/x.md"])
        self.assertEqual(check_rule_coverage.unknown_scope_rules(scope, rules), [])

    def test_cs_2_6_rule_level_entry_with_unknown_rule_id_is_reported(self):
        rules = check_rule_coverage.index_rules(INDEX)
        scope = [("spec/b/c.md", ("T1", "T9"))]
        unknown = check_rule_coverage.unknown_scope_rules(scope, rules)
        self.assertEqual(unknown, [("spec/b/c.md", "T9")])

    def test_cs_2_6_rule_id_defined_in_another_file_is_reported(self):
        rules = classified_rules()
        scope = [("spec/b/c.md", ("E3-3.2",))]
        unknown = check_rule_coverage.unknown_scope_rules(scope, rules)
        self.assertEqual(unknown, [("spec/b/c.md", "E3-3.2")])
        findings = check_rule_coverage.uncovered(rules, CLASSES, set(), set())
        self.assertEqual(check_rule_coverage.blocking(findings, rules, scope), [])

    def test_cs_2_6_unknown_rule_id_is_not_in_scope(self):
        rules = check_rule_coverage.index_rules(INDEX)
        scope = [("spec/x.md", ("T1",))]
        self.assertEqual(check_rule_coverage.scope_rules(scope, rules), set())

    def test_cs_2_1_suffixed_citation_covers_its_rule(self):
        cases = check_rule_coverage.cited_in_cases(["id: a\nrules: [E4-6.9a]\n"])
        self.assertTrue(check_rule_coverage.is_covered("E4-6.9a", cases))
        rules = [("spec/a.md", "E4-6.9a"), ("spec/a.md", "E4-6.9b")]
        findings = check_rule_coverage.uncovered(rules, CLASSES, cases, set())
        self.assertEqual(findings, [("behavioral", "E4-6.9b")])

    def test_cs_2_1_suffixed_citation_covers_its_parent_section_but_not_its_sibling(self):
        self.assertTrue(check_rule_coverage.is_covered("E4-6", {"E4-6.9a"}))
        self.assertFalse(check_rule_coverage.is_covered("E4-6.9", {"E4-6.9a"}))
        self.assertFalse(check_rule_coverage.is_covered("E4-6.9b", {"E4-6.9a"}))

    def test_cs_2_1_item_citation_does_not_cover_a_suffixed_rule(self):
        self.assertTrue(check_rule_coverage.is_covered("E4-6", {"E4-6.9"}))
        self.assertFalse(check_rule_coverage.is_covered("E4-6.9a", {"E4-6.9"}))

    def test_t1_reads_suffixed_rule_ids_in_text(self):
        cited = check_rule_coverage.cited_in_text("checks CS-2.4a, SEC-3.2a and T2b; PLN-5.1")
        self.assertEqual(cited, {"CS-2.4a", "SEC-3.2a", "T2b", "PLN-5.1"})

    def test_t1_reads_suffixed_rule_inside_a_range(self):
        self.assertEqual(check_rule_coverage.cited_in_text("T1a–T1c"), {"T1a", "T1b", "T1c"})
        self.assertEqual(check_rule_coverage.cited_in_text("T1–T3a"), {"T1", "T2", "T3a"})

    def test_t1_classifies_vs_rules_as_behavioral(self):
        self.assertEqual(classify("VS-1"), "behavioral")

    def test_t1_classifies_exe_rules_as_behavioral(self):
        self.assertEqual(classify("EXE-2.3"), "behavioral")
        self.assertEqual(classify("EXE-6.1"), "behavioral")

    def test_t1_classifies_sqj_rules_as_behavioral(self):
        self.assertEqual(classify("SQJ-2.4"), "behavioral")
        self.assertEqual(classify("SQJ-9"), "behavioral")

    def test_t1_classifies_arc_6_mig_and_dep_rules_as_behavioral(self):
        self.assertEqual(classify("ARC-6.5a"), "behavioral")
        self.assertEqual(classify("MIG-3.2"), "behavioral")
        self.assertEqual(classify("DEP-4.1"), "behavioral")
        self.assertEqual(classify("ARC-4.1"), "unclassified")

    def test_cs_2_6a_reads_rust_test_functions(self):
        text = (
            "#[test]\nfn mig_3_1_reads() {}\nfn helper() {}\n"
            "#[cfg(test)]\nmod tests {\n    #[test]\n    #[ignore = \"slow\"]\n"
            "    fn dep_3_2_lists() {}\n}\n"
        )
        names = check_rule_coverage.rust_test_names(text)
        self.assertEqual(names, ["mig_3_1_reads", "dep_3_2_lists"])

    def test_cs_2_6a_reads_only_python_test_functions_after_their_test_prefix(self):
        text = (
            "def test_arc_6_4_x():\n    pass\n\n"
            "class A:\n    def arc_6_5_y(self):\n        pass\n"
        )
        names = check_rule_coverage.python_test_names(text)
        self.assertEqual(names, ["arc_6_4_x"])
        self.assertEqual(check_rule_coverage.cited_in_tests(names), {"ARC-6.4"})

    def test_cs_2_6a_maps_a_test_name_to_its_rule_id(self):
        rule_of = check_rule_coverage.rule_of_test_name
        self.assertEqual(rule_of("arc_5_7_reads_x"), "ARC-5.7")
        self.assertEqual(rule_of("arc_6_5a_shares"), "ARC-6.5a")
        self.assertEqual(rule_of("mig_3_2a_reads_x"), "MIG-3.2a")
        self.assertEqual(rule_of("dep_4_1"), "DEP-4.1")
        self.assertEqual(rule_of("e0a_1_2_reads"), "E0A-1.2")
        self.assertEqual(rule_of("oss_2_4b_keeps"), "OSS-2.4b")
        self.assertEqual(rule_of("arc_5"), "ARC-5")
        self.assertIsNone(rule_of("mig_reads"))
        self.assertIsNone(rule_of("reads_the_model"))

    def test_cs_2_6a_test_named_after_a_rule_covers_it_with_item_and_suffix_matching(self):
        tests = check_rule_coverage.cited_in_tests(["mig_3_3a_keeps_digits", "dep_3_2_1_lists"])
        rules = [
            ("spec/m.md", "MIG-3"),
            ("spec/m.md", "MIG-3.3"),
            ("spec/m.md", "MIG-3.3a"),
            ("spec/d.md", "DEP-3.2"),
        ]
        findings = check_rule_coverage.uncovered(rules, CLASSES, set(), set(), tests)
        self.assertEqual(findings, [("behavioral", "MIG-3.3")])
        self.assertEqual(check_rule_coverage.coverage_counts(rules, CLASSES, tests, []), (3, 0))

    def test_cs_2_6a_test_name_of_any_behavioral_prefix_counts(self):
        tests = check_rule_coverage.cited_in_tests(["e3_3_2_resolves", "cat_7_2_reads"])
        self.assertEqual(tests, {"E3-3.2", "CAT-7.2"})
        rules = [("spec/a.md", "E3-3.2"), ("spec/a.md", "CAT-7.2"), ("spec/a.md", "E0A-1")]
        findings = check_rule_coverage.uncovered(rules, CLASSES, set(), set(), tests)
        self.assertEqual(findings, [("behavioral", "E0A-1")])

    def test_cs_2_6a_plain_python_function_named_after_a_rule_does_not_count(self):
        names = check_rule_coverage.python_test_names("def e3_3_2_resolves():\n    pass\n")
        self.assertEqual(names, [])
        rules = [("spec/a.md", "E3-3.2")]
        findings = check_rule_coverage.uncovered(rules, CLASSES, set(), set(), set())
        self.assertEqual(findings, [("behavioral", "E3-3.2")])

    def test_cs_2_6a_process_rule_is_never_covered_by_a_test(self):
        tests = check_rule_coverage.cited_in_tests(["cs_4_2_reads", "wf_6_4_trailer"])
        self.assertEqual(tests, {"CS-4.2", "WF-6.4"})
        rules = [("spec/b.md", "CS-4.2"), ("spec/b.md", "WF-6.4")]
        findings = check_rule_coverage.uncovered(rules, CLASSES, set(), set(), tests)
        self.assertEqual(findings, [("process", "CS-4.2"), ("process", "WF-6.4")])
        self.assertEqual(check_rule_coverage.coverage_counts(rules, CLASSES, tests, []), (0, 0))

    def test_cs_2_6b_reads_exemptions_with_their_reason(self):
        text = "# Exempt.\n\nCAT-7.2 a definition\nT1\n"
        self.assertEqual(
            check_rule_coverage.exempt_rules(text), [("CAT-7.2", "a definition"), ("T1", "")]
        )

    def test_cs_2_6b_exempt_rule_is_covered(self):
        rules = check_rule_coverage.index_rules(INDEX)
        exempt = [("E3-3.2", "a definition"), ("CS-4.2", "superseded")]
        findings = check_rule_coverage.uncovered(rules, CLASSES, {"CAT-7.2"}, {"T1"}, (), exempt)
        self.assertEqual(findings, [("unclassified", "ZZ-1")])
        self.assertEqual(check_rule_coverage.coverage_counts(rules, CLASSES, set(), exempt), (0, 2))

    def test_cs_2_6b_unknown_exemption_or_missing_reason_is_reported(self):
        rules = check_rule_coverage.index_rules(INDEX)
        exempt = [("E3-3.2", "a definition"), ("E3-9.9", "typo"), ("T1", "")]
        self.assertEqual(
            check_rule_coverage.invalid_exemptions(exempt, rules),
            [("E3-9.9", "spec/INDEX.md does not define it"), ("T1", "the line gives no reason")],
        )


SCRIPT = pathlib.Path(__file__).resolve().parent / "check_rule_coverage.py"

# A repository of its own for the gate of CS-2.6h: T1 is declared by the job of its row, T2 is
# named only by a step name and a comment, WF-1 only by the review-pr skill, E3-1 is exempt.
FIXTURE_RULES = """\
# A. Rules

| T1 | The suite runs on every pull request. |
| T2 | The report is printed. |
| WF-1 | Branches are named by their kind. |
- **E3-1** A definition of words,
  with no observable behavior.
"""
FIXTURE_INDEX = """\
| File | Line | Kind | Entry |
|---|---|---|---|
| [a.md](a.md#L3) | 3 | rule | T1 |
| [a.md](a.md#L4) | 4 | rule | T2 |
| [a.md](a.md#L5) | 5 | rule | WF-1 |
| [a.md](a.md#L6) | 6 | rule | E3-1 |
"""
FIXTURE_CATALOGUE = """\
# 9. Continuous integration

## CI-1 On every pull request

| Check name | Command or mechanism | Enforces | Blocks |
|---|---|---|---|
| `suite` | Runs the suite | T1 | Yes |

## CI-2 Scheduled

| Check name | Schedule | Action |
|---|---|---|
| `watch` | Daily | Opens an issue |
"""
FIXTURE_CI = """\
name: ci
on:
  pull_request:
jobs:
  suite:
    # enforces: T1
    name: suite
    runs-on: ubuntu-latest
    steps:
      # Prints the report of T2.
      - name: Print the report (T2)
        run: echo report
"""
FIXTURE_WATCH = """\
name: watch
on:
  schedule:
    - cron: "1 2 * * *"
jobs:
  watch:
    # enforces:
    name: watch
    runs-on: ubuntu-latest
"""
FIXTURE_FILES = {
    "spec/a.md": FIXTURE_RULES,
    "spec/INDEX.md": FIXTURE_INDEX,
    "spec/README.md": README,
    "spec/coverage-scope.txt": "spec/a.md\n",
    "spec/coverage-exempt.txt": 'E3-1 "A definition of words, with no observable behavior" a definition\n',
    "spec/09-continuous-integration.md": FIXTURE_CATALOGUE,
    ".github/workflows/ci.yml": FIXTURE_CI,
    ".github/workflows/watch.yml": FIXTURE_WATCH,
    ".claude/skills/review-pr/SKILL.md": "- Check that branches follow WF-1.\n",
}
REVIEW_ONLY = "WF-1 review-pr the name of a branch is read in review\nT2 maintainer only a person reads the report\n"


def run_check(**changes):
    """Exit status and output of the check on FIXTURE_FILES with `changes` (path with `/` written
    `__`, `.` written `_dot_`; None removes the file)."""
    files = dict(FIXTURE_FILES)
    for key, text in changes.items():
        files[key.replace("__", "/").replace("_dot_", ".")] = text
    with tempfile.TemporaryDirectory() as directory:
        root = pathlib.Path(directory)
        for path, text in files.items():
            if text is not None:
                (root / path).parent.mkdir(parents=True, exist_ok=True)
                (root / path).write_text(text, encoding="utf-8")
        result = subprocess.run(
            [sys.executable, "-I", str(SCRIPT), str(root)], capture_output=True, text=True, check=False
        )
    return result.returncode, result.stdout


def fixture_enforces():
    """The `Enforces` items of the fixture catalogue."""
    return check_rule_coverage.check_catalogue.catalogue_enforces(FIXTURE_CATALOGUE)


def fixture_workflows(ci=FIXTURE_CI):
    """The parsed fixture workflows."""
    parse = check_rule_coverage.check_catalogue.parse_workflow
    return [parse(ci, "ci.yml"), parse(FIXTURE_WATCH, "watch.yml")]


class DeclaredCoverageTest(unittest.TestCase):
    """CS-2.6c: process rules covered by a declared CI check or by spec/review-only.txt."""

    def test_cs_2_6c_a_declared_job_covers_the_rules_of_its_row(self):
        covered = check_rule_coverage.ci_covered(fixture_enforces(), fixture_workflows(), {"T1", "T2", "WF-1"})
        self.assertEqual(covered, {"T1"})

    def test_cs_2_6c_a_range_counts_each_rule_id_the_index_defines(self):
        self.assertEqual(check_rule_coverage.declared_rules("R8–R14", {"R8", "R9", "R14", "R20"}), {"R8", "R9", "R14"})
        self.assertEqual(check_rule_coverage.declared_rules("E6-5.4", set()), {"E6-5.4"})
        enforces = ({"suite": ("T1–T3",)}, {})
        ci = FIXTURE_CI.replace("# enforces: T1", "# enforces: T1–T3")
        covered = check_rule_coverage.ci_covered(enforces, fixture_workflows(ci), {"T1", "T3"})
        self.assertEqual(covered, {"T1", "T3"})

    def test_cs_2_6c_a_job_whose_declaration_differs_or_is_missing_covers_nothing(self):
        for ci in (FIXTURE_CI.replace("# enforces: T1", "# enforces: T1, T2"),
                   FIXTURE_CI.replace("    # enforces: T1\n", "")):
            with self.subTest(ci=ci):
                self.assertEqual(check_rule_coverage.ci_covered(fixture_enforces(), fixture_workflows(ci), {"T1"}), set())

    def test_cs_2_6c_a_row_without_a_job_covers_nothing(self):
        enforces = ({"suite": ("T1",), "absent": ("T2",)}, {})
        self.assertEqual(check_rule_coverage.ci_covered(enforces, fixture_workflows(), {"T1", "T2"}), {"T1"})

    def test_cs_2_6c_reads_review_only_lines_with_their_checker_and_reason(self):
        text = "# Review only.\n\nWF-1 review-pr read in review\nT2 maintainer\n"
        self.assertEqual(
            check_rule_coverage.review_entries(text),
            [("WF-1", "review-pr", "read in review"), ("T2", "maintainer", "")],
        )

    def test_cs_2_6c_a_review_only_line_is_checked(self):
        rules = [("spec/a.md", rule) for rule in ("T1", "T2", "WF-1", "WF-2")]
        entries = [
            ("WF-1", "review-pr", "read in review"),
            ("WF-2", "review-pr", "read in review"),
            ("T1", "reviewer", "a person"),
            ("T2", "maintainer", ""),
            ("WF-9", "maintainer", "a typo"),
        ]
        problems = check_rule_coverage.review_problems(entries, rules, {"WF-1"})
        self.assertEqual(
            problems,
            [
                ("WF-2", "no item of the review-pr skill names it"),
                ("T1", "checker `reviewer` is none of review-pr, maintainer, specification-session"),
                ("T2", "the line gives no reason"),
                ("WF-9", "spec/INDEX.md does not define it"),
            ],
        )
        self.assertEqual(check_rule_coverage.review_covered(entries, problems), {("WF-1", "review-pr")})

    def test_cs_2_6c_counts_process_rules_by_ci_and_by_review_per_checker(self):
        review = {("WF-1", "review-pr"), ("T2", "maintainer"), ("E3-1", "maintainer")}
        self.assertEqual(
            check_rule_coverage.review_counts({"T1", "T2", "WF-1"}, {"T1", "R8"}, review),
            (1, {"review-pr": 1, "maintainer": 1, "specification-session": 0}),
        )

    def test_cs_2_6c_a_process_rule_may_not_be_exempt(self):
        exempt = [("E3-1", "a definition"), ("T2", "read by a person")]
        self.assertEqual(check_rule_coverage.exempt_process_rules(exempt, CLASSES), ["T2"])

    def test_cs_2_6c_gated_declared_check_and_review_only_lines_cover_and_are_counted(self):
        status, output = run_check(**{"spec__review-only_dot_txt": REVIEW_ONLY})
        self.assertEqual(status, 0, output)
        self.assertIn("CS-2.6c: 1 process rules covered by CI, 2 by review (1 by review-pr, 1 by maintainer, "
                      "0 by specification-session)", output)

    def test_cs_2_6c_gated_step_name_and_comment_cover_nothing(self):
        status, output = run_check(**{"spec__review-only_dot_txt": "WF-1 review-pr read in review\n"})
        self.assertEqual(status, 1)
        self.assertIn("error: T2: process rule without a CI check or review item", output)

    def test_cs_2_6c_gated_skill_alone_covers_nothing(self):
        status, output = run_check(**{"spec__review-only_dot_txt": "T2 maintainer only a person reads it\n"})
        self.assertEqual(status, 1)
        self.assertIn("error: WF-1:", output)

    def test_cs_2_6c_gated_review_pr_line_without_a_skill_item_fails(self):
        status, output = run_check(
            **{"spec__review-only_dot_txt": REVIEW_ONLY, ".claude__skills__review-pr__SKILL_dot_md": "- Nothing.\n"}
        )
        self.assertEqual(status, 1)
        self.assertIn("::error title=rule-coverage::CS-2.6c: WF-1: no item of the review-pr skill names it", output)

    def test_cs_2_6c_gated_process_rule_in_the_exemptions_fails(self):
        exempt = FIXTURE_FILES["spec/coverage-exempt.txt"] + 'T2 "The report is printed." read by a person\n'
        status, output = run_check(**{"spec__review-only_dot_txt": REVIEW_ONLY, "spec__coverage-exempt_dot_txt": exempt})
        self.assertEqual(status, 1)
        self.assertIn("CS-2.6c: T2: a process rule is listed in spec/coverage-exempt.txt", output)


class ExemptionClauseTest(unittest.TestCase):
    """CS-2.6f: an exemption quotes the clause of its rule that has no observable behavior."""

    PLACES = {"E3-1": ("spec/a.md", 6), "T2": ("spec/a.md", 4)}

    def problems(self, text):
        return check_rule_coverage.exemption_problems(text, self.PLACES, lambda path: FIXTURE_RULES)

    def test_cs_2_6f_reads_the_text_of_a_rule_with_its_continuation_lines(self):
        self.assertEqual(
            check_rule_coverage.rule_text(FIXTURE_RULES, 6),
            "- **E3-1** A definition of words, with no observable behavior.",
        )
        self.assertEqual(check_rule_coverage.rule_text(FIXTURE_RULES, 4), "| T2 | The report is printed. |")

    def test_cs_2_6f_a_clause_found_word_for_word_passes(self):
        self.assertEqual(self.problems('# Exempt.\n\nE3-1 "A definition of   words, with" a definition\n'), [])

    def test_cs_2_6f_a_clause_not_found_word_for_word_fails(self):
        self.assertEqual(
            self.problems('E3-1 "a definition of words" a definition\n'),
            [("E3-1", 'the clause "a definition of words" is not in the text of the rule')],
        )

    def test_cs_2_6f_a_line_without_a_quoted_clause_or_reason_fails(self):
        self.assertEqual(
            self.problems('E3-1 a definition\nT2 "The report"\n'),
            [
                ("E3-1", check_rule_coverage.FORM_PROBLEM),
                ("T2", check_rule_coverage.FORM_PROBLEM),
            ],
        )

    def test_cs_2_6f_gated_clause_not_found_fails(self):
        exempt = 'E3-1 "no such words" a definition\n'
        status, output = run_check(**{"spec__review-only_dot_txt": REVIEW_ONLY, "spec__coverage-exempt_dot_txt": exempt})
        self.assertEqual(status, 1)
        self.assertIn('::error title=rule-coverage::CS-2.6f: E3-1: the clause "no such words"', output)


CARGO_TOML = '[workspace]\nmembers = ["crates/*"]\n\n[workspace.package]\nversion = "1.7.0"\nedition = "2021"\n'


class DeferralLineTest(unittest.TestCase):
    """CS-2.6f: a rule specified before its implementation is deferred to a later version."""

    PLACES = ExemptionClauseTest.PLACES

    def problems(self, text, version="1.7.0"):
        return check_rule_coverage.exemption_problems(text, self.PLACES, lambda path: FIXTURE_RULES, version)

    def test_cs_2_6f_reads_the_workspace_version(self):
        self.assertEqual(check_rule_coverage.workspace_version(CARGO_TOML), "1.7.0")
        self.assertIsNone(check_rule_coverage.workspace_version('[package]\nversion = "1.0.0"\n'))
        self.assertIsNone(check_rule_coverage.workspace_version("not = [toml"))

    def test_cs_2_6f_versions_compare_by_semver_precedence(self):
        later = check_rule_coverage.later_version
        self.assertTrue(later("1.8.0", "1.7.0"))
        self.assertTrue(later("1.10.0", "1.9.0"))
        self.assertTrue(later("1.8.0", "1.8.0-rc.1"))
        self.assertTrue(later("1.8.0-rc.2", "1.8.0-rc.1"))
        self.assertFalse(later("1.7.0", "1.7.0"))
        self.assertFalse(later("1.8.0-rc.1", "1.8.0"))
        self.assertFalse(later("1.6.9", "1.7.0"))

    def test_cs_2_6f_a_deferral_to_a_later_version_passes(self):
        self.assertEqual(self.problems("E3-1 deferred to 1.8.0 (#994): specified before its implementation\n"), [])
        self.assertEqual(self.problems("T2 deferred to 1.8.0-rc.1 (#12): not yet\n"), [])

    def test_cs_2_6f_a_deferral_to_a_version_not_later_than_the_workspace_fails(self):
        for deferred in ("1.7.0", "1.6.0", "1.7.0-rc.1"):
            with self.subTest(deferred=deferred):
                self.assertEqual(
                    self.problems(f"E3-1 deferred to {deferred} (#994): specified before its implementation\n"),
                    [("E3-1", f"deferred to {deferred}, which is not later than the workspace version 1.7.0")],
                )

    def test_cs_2_6f_a_deferral_without_a_readable_workspace_version_fails(self):
        self.assertEqual(
            self.problems("E3-1 deferred to 1.8.0 (#994): later\n", version=None),
            [("E3-1", "deferred, but the version of the workspace Cargo.toml cannot be read")],
        )

    def test_cs_2_6f_a_deferral_line_not_in_its_form_fails(self):
        for line in (
            "E3-1 deferred to 1.8 (#994): no patch number",
            "E3-1 deferred to 1.8.0: no issue",
            "E3-1 deferred to 1.8.0 (#994)",
            "E3-1 deferred to 1.8.0 (994): no hash",
        ):
            with self.subTest(line=line):
                self.assertEqual(
                    self.problems(line + "\n"),
                    [("E3-1", check_rule_coverage.FORM_PROBLEM)],
                )

    def test_cs_2_6f_a_tagged_deferral_is_reported_before_the_gate(self):
        exempt = "E3-1 deferred to 1.7.0 (#994): specified before its implementation\n"
        status, output = run_check(**{"spec__coverage-exempt_dot_txt": exempt, "Cargo_dot_toml": CARGO_TOML})
        self.assertEqual(status, 0, output)
        self.assertIn(
            "report (CS-2.6h, until spec/review-only.txt exists): E3-1: deferred to 1.7.0, which is not later "
            "than the workspace version 1.7.0 (CS-2.6f)",
            output,
        )
        self.assertNotIn("::error", output)

    def test_cs_2_6f_gated_tagged_deferral_fails(self):
        exempt = "E3-1 deferred to 1.7.0 (#994): specified before its implementation\n"
        status, output = run_check(
            **{"spec__coverage-exempt_dot_txt": exempt, "Cargo_dot_toml": CARGO_TOML, "spec__review-only_dot_txt": REVIEW_ONLY}
        )
        self.assertEqual(status, 1)
        self.assertIn(
            "::error title=rule-coverage::CS-2.6f: E3-1: deferred to 1.7.0, which is not later than the workspace "
            "version 1.7.0",
            output,
        )

    def test_cs_2_6f_gated_deferral_to_a_later_version_passes(self):
        exempt = "E3-1 deferred to 1.8.0 (#994): specified before its implementation\n"
        status, output = run_check(
            **{"spec__coverage-exempt_dot_txt": exempt, "Cargo_dot_toml": CARGO_TOML, "spec__review-only_dot_txt": REVIEW_ONLY}
        )
        self.assertEqual(status, 0, output)


class GateTest(unittest.TestCase):
    """CS-2.6h: the coverage rules of 1.8.0 bind once spec/review-only.txt exists."""

    def test_cs_2_6h_without_the_file_the_earlier_rules_apply_and_findings_are_reported(self):
        exempt = "E3-1 a definition\nT2 read by a person\n"
        status, output = run_check(**{"spec__coverage-exempt_dot_txt": exempt})
        self.assertEqual(status, 0, output)
        prefix = "report (CS-2.6h, until spec/review-only.txt exists): "
        self.assertIn(prefix + "WF-1: process rule without a declared CI check or a line of spec/review-only.txt (CS-2.6c)", output)
        self.assertIn(prefix + "T2: a process rule is listed in spec/coverage-exempt.txt (CS-2.6c)", output)
        self.assertIn(prefix + f"E3-1: {check_rule_coverage.FORM_PROBLEM} (CS-2.6f)", output)
        self.assertIn("CS-2.6c: 1 process rules covered by CI, 0 by review", output)
        self.assertNotIn("::error", output)

    def test_cs_2_6h_the_same_findings_fail_once_the_file_exists(self):
        exempt = "E3-1 a definition\nT2 read by a person\n"
        status, output = run_check(**{"spec__coverage-exempt_dot_txt": exempt, "spec__review-only_dot_txt": "WF-1 maintainer x\n"})
        self.assertEqual(status, 1)
        self.assertIn("::error title=rule-coverage::CS-2.6c: T2: a process rule is listed", output)
        self.assertIn("::error title=rule-coverage::CS-2.6f: E3-1:", output)
        self.assertNotIn("report (CS-2.6h", output)

    def test_cs_2_6h_without_the_file_an_earlier_finding_still_fails(self):
        status, output = run_check(**{".github__workflows__ci_dot_yml": FIXTURE_CI.replace("(T2)", "").replace("of T2", "")})
        self.assertEqual(status, 1)
        self.assertIn("error: T2: process rule without a CI check or review item", output)

    def test_cs_2_6h_the_check_reports_on_this_repository(self):
        root = pathlib.Path(__file__).resolve().parent.parent.parent
        result = subprocess.run(
            [sys.executable, "-I", str(SCRIPT), str(root)], capture_output=True, text=True, check=False
        )
        print(result.stdout)
        self.assertIn("title=rule-coverage::CS-2.6c:", result.stdout)
        if not (root / check_rule_coverage.GATE_FILE).is_file():
            self.assertIn("title=rule-coverage::CS-2.6h:", result.stdout)


class RuleClassesTest(unittest.TestCase):
    """CS-2.6d: the rule classes come from the prefix lists of spec/README.md."""

    def test_cs_2_6d_a_stage_range_covers_each_stage_and_its_sub_stages(self):
        for rule in ("E0-1", "E0A-2.1", "E0H-3", "E6-7.10", "E3-3.5a"):
            with self.subTest(rule=rule):
                self.assertEqual(classify(rule), "behavioral")
        self.assertEqual(classify("E7-1"), "unclassified")
        self.assertEqual(classify("E0AB-1"), "unclassified")

    def test_cs_2_6d_an_area_with_a_number_covers_only_that_number(self):
        self.assertEqual(classify("OSS-2"), "behavioral")
        self.assertEqual(classify("OSS-2.4b"), "behavioral")
        self.assertEqual(classify("OSS-1.2"), "process")
        self.assertEqual(classify("OSS-21"), "unclassified")
        self.assertEqual(classify("ARC-4.1"), "unclassified")

    def test_cs_2_6d_a_single_letter_covers_rule_ids_without_a_hyphen(self):
        self.assertEqual(classify("T1a"), "process")
        self.assertEqual(classify("S8"), "process")
        self.assertEqual(classify("F28"), "backlog")
        self.assertEqual(classify("S-1"), "unclassified")

    def test_cs_2_6d_a_prefix_added_to_the_readme_is_classified_without_a_code_change(self):
        readme = README.replace("`OSS-4`)", "`OSS-4`, `ZZ`)")
        classes = check_rule_coverage.read_rule_classes(readme)
        self.assertEqual(check_rule_coverage.classify("ZZ-1", classes), "process")
        self.assertEqual(classify("ZZ-1"), "unclassified")

    def test_cs_2_6d_a_list_reads_past_a_nested_parenthesis(self):
        self.assertEqual(classify("EXE-2.3"), "behavioral")
        self.assertEqual(classify("VS-1b"), "behavioral")

    def test_cs_2_6d_a_sub_stage_range_between_two_code_spans_is_read(self):
        readme = README.replace("`E0…E6`, each with its sub-stages", "`E1`, each with its sub-stages")
        readme = readme.replace("(`E0A`…`E0H`)", "(`E0A`…`E0C`)")
        classes = check_rule_coverage.read_rule_classes(readme)
        for rule in ("E0A-1", "E0B-2.1", "E0C-3"):
            with self.subTest(rule=rule):
                self.assertEqual(check_rule_coverage.classify(rule, classes), "behavioral")
        self.assertEqual(check_rule_coverage.classify("E0D-1", classes), "unclassified")
        self.assertEqual(check_rule_coverage.classify("E0-1", classes), "unclassified")

    def test_cs_2_6d_a_list_without_its_closing_parenthesis_fails(self):
        with self.assertRaises(check_rule_coverage.RuleClassError):
            check_rule_coverage.read_rule_classes("**Behavioral rules** (`STG`, (`CAT`)")

    def test_cs_2_6d_thr_is_a_process_prefix(self):
        self.assertEqual(classify("THR-2.1"), "process")

    def test_cs_2_6d_a_readme_without_a_list_fails(self):
        for label in ("**Behavioral rules**", "**Process rules**", "Backlog items"):
            with self.subTest(label=label):
                with self.assertRaises(check_rule_coverage.RuleClassError):
                    check_rule_coverage.read_rule_classes(README.replace(label, "Other"))

    def test_cs_2_6d_a_token_that_is_not_a_prefix_fails(self):
        with self.assertRaises(check_rule_coverage.RuleClassError):
            check_rule_coverage.read_rule_classes(README.replace("`EXE`", "`exe`"))

    def test_cs_2_6d_an_unclassified_rule_fails_outside_the_coverage_scope(self):
        rules = check_rule_coverage.index_rules(INDEX)
        findings = check_rule_coverage.uncovered(rules, CLASSES, {"E3-3.2", "CAT-7.2"}, {"T1", "CS-4.2"})
        self.assertEqual(findings, [("unclassified", "ZZ-1")])
        self.assertEqual(check_rule_coverage.blocking(findings, rules, []), [("unclassified", "ZZ-1")])

    def test_cs_2_6d_an_uncovered_rule_outside_the_scope_is_only_reported(self):
        rules = check_rule_coverage.index_rules(INDEX)
        findings = check_rule_coverage.uncovered(rules, CLASSES, set(), {"T1", "CS-4.2"})
        self.assertEqual(check_rule_coverage.blocking(findings, rules, [("spec/b/c.md", None)]),
                         [("unclassified", "ZZ-1")])

    def test_cs_2_6d_the_readme_of_the_repository_classifies_every_rule_of_its_index(self):
        root = pathlib.Path(__file__).resolve().parent.parent.parent
        classes = check_rule_coverage.read_rule_classes((root / "spec" / "README.md").read_text(encoding="utf-8"))
        rules = check_rule_coverage.index_rules((root / "spec" / "INDEX.md").read_text(encoding="utf-8"))
        unclassified = [rule for _, rule in rules if check_rule_coverage.classify(rule, classes) == "unclassified"]
        self.assertEqual(unclassified, [])
        self.assertEqual(check_rule_coverage.classify("E0A-1", classes), "behavioral")


if __name__ == "__main__":
    unittest.main()

"""CI-6.2: the decision whether a pull request is a text-only change, which lets the build jobs
skip their work. Run: python3 -m unittest discover -s scripts/ci -p 'test_text_only_change.py'"""
import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import text_only_change  # noqa: E402


class TextOnlyPathsTest(unittest.TestCase):
    """CI-6.2: which sets of changed files make a text-only change."""

    def test_ci_6_2_only_markdown_is_text_only(self):
        self.assertTrue(text_only_change.is_text_only(["README.md", "spec/09-continuous-integration.md"]))

    def test_ci_6_2_markdown_with_a_rust_file_is_not_text_only(self):
        self.assertFalse(text_only_change.is_text_only(["README.md", "crates/core/src/lib.rs"]))

    def test_ci_6_2_a_contract_schema_is_not_text_only(self):
        self.assertFalse(text_only_change.is_text_only(
            ["spec/contracts/README.md", "spec/contracts/schemas/plan.schema.json"]))

    def test_ci_6_2_the_two_coverage_lists_are_text_only(self):
        self.assertTrue(text_only_change.is_text_only(["spec/coverage-exempt.txt", "spec/coverage-scope.txt"]))
        self.assertTrue(text_only_change.is_text_only(["spec/coverage-exempt.txt", "spec/08-conformance-suite.md"]))

    def test_ci_6_2_the_required_checks_list_is_text_only(self):
        self.assertTrue(text_only_change.is_text_only(["spec/required-checks.txt"]))
        self.assertTrue(text_only_change.is_text_only(["spec/required-checks.txt", "spec/09-continuous-integration.md"]))

    def test_ci_6_2_a_workflow_file_is_not_text_only(self):
        self.assertFalse(text_only_change.is_text_only(["README.md", ".github/workflows/ci.yml"]))

    def test_ci_6_2_another_text_file_is_not_text_only(self):
        for path in ("spec/other.txt", "coverage-exempt.txt", "conformance/cases/a/coverage-scope.txt",
                     "required-checks.txt", "README.MD", "docs/notes.markdown", "scripts/ci/check.md.py"):
            with self.subTest(path=path):
                self.assertFalse(text_only_change.is_text_only([path]))

    def test_ci_6_2_no_changed_file_is_not_text_only(self):
        self.assertFalse(text_only_change.is_text_only([]))


class DecisionTest(unittest.TestCase):
    """CI-6.2: only a pull request may skip work; a push to main runs every job."""

    def test_ci_6_2_a_text_only_pull_request_skips_the_build_jobs(self):
        self.assertTrue(text_only_change.decide("pull_request", lambda: ["README.md"]))

    def test_ci_6_2_a_code_pull_request_runs_every_job(self):
        self.assertFalse(text_only_change.decide("pull_request", lambda: ["README.md", "Cargo.lock"]))

    def test_ci_6_2_a_push_to_main_runs_every_job_without_reading_the_changes(self):
        def unread():
            raise AssertionError("a push never reads the changed files")

        self.assertFalse(text_only_change.decide("push", unread))

    def test_ci_6_2_any_other_event_runs_every_job(self):
        for event in ("workflow_dispatch", "schedule", "merge_group", ""):
            with self.subTest(event=event):
                self.assertFalse(text_only_change.decide(event, lambda: ["README.md"]))


class OutputTest(unittest.TestCase):
    """CI-6.2: the decision is written as the step output `text_only`."""

    def test_ci_6_2_the_output_line_is_true_or_false(self):
        self.assertEqual(text_only_change.output_line(True), "text_only=true\n")
        self.assertEqual(text_only_change.output_line(False), "text_only=false\n")


if __name__ == "__main__":
    unittest.main()

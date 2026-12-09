"""Unit tests of the dependency watch (spec/09-continuous-integration.md CI-2 `dependency-watch`).

Run: python3 -m unittest discover -s scripts/ci -p 'test_dependency_watch.py'

The report fixture has the shape cargo-deny 0.20 writes with `--format json`: one diagnostic per
line, the advisory under `fields.advisory`, and for a yanked crate a label whose span is the
`name version source` line of the lockfile cargo-deny synthesizes.
"""
import json
import pathlib
import sys
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import dependency_watch  # noqa: E402

RUN_URL = "https://github.com/owner/repository/actions/runs/42"


def diagnostic(severity, code, message, labels=(), advisory=None):
    """One line of a cargo-deny JSON report."""
    fields = {"severity": severity, "code": code, "message": message, "labels": list(labels)}
    if advisory is not None:
        fields["advisory"] = advisory
    return json.dumps({"type": "diagnostic", "fields": fields})


def lock_label(name, version, message):
    """A label on the synthesized lockfile line of a crate."""
    return {
        "message": message,
        "span": f"{name} {version} registry+https://github.com/rust-lang/crates.io-index",
        "line": 1,
        "column": 1,
    }


REPORT = "\n".join([
    "not a JSON line",
    diagnostic(
        "error", "vulnerability", "Use after free",
        [lock_label("time", "0.1.43", "security vulnerability detected")],
        {"id": "RUSTSEC-2020-0071", "package": "time"},
    ),
    diagnostic(
        "error", "unsound", "Unsound API",
        [lock_label("time", "0.1.43", "unsound advisory detected")],
        {"id": "RUSTSEC-2020-0071", "package": "time"},
    ),
    diagnostic(
        "error", "unmaintained", "No longer maintained",
        [lock_label("ansi_term", "0.12.1", "unmaintained advisory detected")],
        {"id": "RUSTSEC-2021-0139", "package": "ansi_term"},
    ),
    diagnostic(
        "error", "yanked", "detected yanked crate (try `cargo update -p bytes`)",
        [lock_label("bytes", "1.6.0", "yanked version")],
    ),
    diagnostic(
        "warning", "unmaintained", "Warned, does not fail",
        [lock_label("other", "1.0.0", "unmaintained advisory detected")],
        {"id": "RUSTSEC-2099-0001", "package": "other"},
    ),
    diagnostic(
        "warning", "yanked", "detected yanked crate (try `cargo update -p warned`)",
        [lock_label("warned", "2.0.0", "yanked version")],
    ),
    json.dumps({"type": "summary", "fields": {"advisories": {"errors": 4}}}),
])


class DependencyWatchTest(unittest.TestCase):
    """CI-2 `dependency-watch`."""

    def test_ci_2_dependency_watch_lists_each_failing_advisory_once(self):
        diagnostics = dependency_watch.read_diagnostics(REPORT)
        self.assertEqual(dependency_watch.advisory_ids(diagnostics), ["RUSTSEC-2020-0071", "RUSTSEC-2021-0139"])

    def test_ci_2_dependency_watch_lists_the_yanked_crates(self):
        diagnostics = dependency_watch.read_diagnostics(REPORT)
        self.assertEqual(dependency_watch.yanked_crates(diagnostics), ["bytes 1.6.0"])

    def test_ci_2_dependency_watch_the_report_has_the_advisories_the_crates_and_the_run(self):
        body = dependency_watch.report(dependency_watch.read_diagnostics(REPORT), RUN_URL)
        self.assertIn("- `RUSTSEC-2020-0071`\n", body)
        self.assertIn("- `RUSTSEC-2021-0139`\n", body)
        self.assertIn("- `bytes 1.6.0`\n", body)
        self.assertIn(RUN_URL, body)
        self.assertNotIn("RUSTSEC-2099-0001", body)
        self.assertNotIn("warned", body)

    def test_ci_2_dependency_watch_a_failure_without_advisory_or_yanked_crate_still_links_the_run(self):
        body = dependency_watch.report([], RUN_URL)
        self.assertEqual(body.count("none\n"), 2)
        self.assertIn(RUN_URL, body)

    def test_ci_2_dependency_watch_an_open_issue_receives_a_comment(self):
        issues = [
            {"number": 3, "title": dependency_watch.TITLE, "pull_request": {}},
            {"number": 5, "title": "Another issue"},
            {"number": 7, "title": dependency_watch.TITLE},
        ]
        self.assertEqual(dependency_watch.open_issue_number(issues), 7)

    def test_ci_2_dependency_watch_without_an_open_issue_one_is_opened(self):
        self.assertIsNone(dependency_watch.open_issue_number([{"number": 5, "title": "Another issue"}]))

    def test_ci_2_dependency_watch_the_issue_is_labeled_impl_with_the_spec_title(self):
        self.assertEqual(dependency_watch.LABEL, "impl")
        self.assertEqual(dependency_watch.TITLE, "Dependency check fails on main")


if __name__ == "__main__":
    unittest.main()

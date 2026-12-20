"""Unit tests of the ruleset watch (spec/09-continuous-integration.md CI-2 `ruleset-watch`, CI-3.3).

Run: python3 -m unittest discover -s scripts/ci -p 'test_ruleset_watch.py'

The rules fixture has the shape of `GET /repos/{owner}/{repo}/rules/branches/main`: every active
rule that applies to the branch, from every ruleset, with the required checks of a
`required_status_checks` rule under `parameters.required_status_checks`.
"""
import contextlib
import io
import pathlib
import sys
import tempfile
import unittest
import urllib.error
from unittest import mock

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import ruleset_watch  # noqa: E402

RUN_URL = "https://github.com/owner/repository/actions/runs/42"
REQUIRED = """\
# Required status checks of the ruleset of `main` (CI-3.3).
# Lines starting with `#` are comments.
format
lint

platforms (windows-x86_64)
"""


def status_checks_rule(*contexts):
    """One `required_status_checks` rule of the branch rules response."""
    return {
        "type": "required_status_checks",
        "ruleset_id": 1,
        "parameters": {
            "strict_required_status_checks_policy": False,
            "required_status_checks": [{"context": context} for context in contexts],
        },
    }


class FakeApi:
    """Answers the GitHub REST calls of the watch from fixtures and records every call."""

    def __init__(self, rules, issues=()):
        self.rules = rules
        self.issues = list(issues)
        self.calls = []

    def __call__(self, method, path, payload=None):
        self.calls.append((method, path, payload))
        if path.startswith("/repos/owner/repository/rules/branches/main"):
            return self.rules if path.endswith("&page=1") else []
        if method == "GET" and path.startswith("/repos/owner/repository/issues?"):
            return self.issues if path.endswith("&page=1") else []
        if method == "POST" and path == "/repos/owner/repository/issues":
            return {"number": 9, "html_url": "https://github.com/owner/repository/issues/9"}
        if method == "POST" and path.endswith("/comments"):
            return {"html_url": "https://github.com/owner/repository/issues/7#issuecomment-1"}
        raise AssertionError(f"unexpected call {method} {path}")

    def writes(self):
        """The POST calls, the only calls that change anything."""
        return [call for call in self.calls if call[0] == "POST"]


def run(api):
    """Run the watch on REQUIRED against `api`."""
    return ruleset_watch.run("owner/repository", REQUIRED, RUN_URL, api)


class RulesetWatchTest(unittest.TestCase):
    """CI-2 `ruleset-watch`, CI-3.3."""

    def test_ci_3_3_reads_the_required_checks_without_comments_or_blanks(self):
        self.assertEqual(
            ruleset_watch.required_checks(REQUIRED), ["format", "lint", "platforms (windows-x86_64)"]
        )

    def test_ci_3_3_reads_the_live_checks_of_every_status_checks_rule(self):
        rules = [{"type": "deletion"}, status_checks_rule("format"), status_checks_rule("lint", "extra")]
        self.assertEqual(ruleset_watch.live_checks(rules), {"format", "lint", "extra"})

    def test_ci_3_3_the_comparison_lists_the_missing_and_the_extra_checks(self):
        missing, extra = ruleset_watch.compare(["format", "lint", "test"], {"lint", "agent-smoke", "format"})
        self.assertEqual(missing, ["test"])
        self.assertEqual(extra, ["agent-smoke"])

    def test_ci_3_3_equal_checks_have_no_difference(self):
        self.assertEqual(ruleset_watch.compare(["format", "lint"], {"lint", "format"}), ([], []))

    def test_ci_2_ruleset_watch_the_report_lists_both_sides_and_the_run(self):
        body = ruleset_watch.report(["test"], [], RUN_URL)
        self.assertIn("Missing from the ruleset:\n- `test`\n", body)
        self.assertIn("Extra in the ruleset:\nnone\n", body)
        self.assertIn(RUN_URL, body)

    def test_ci_2_ruleset_watch_equal_checks_write_nothing(self):
        api = FakeApi([status_checks_rule("format", "lint", "platforms (windows-x86_64)")])
        self.assertEqual(run(api), 0)
        self.assertEqual(api.writes(), [])

    def test_ci_2_ruleset_watch_a_difference_opens_an_impl_issue_with_the_spec_title(self):
        api = FakeApi([status_checks_rule("format", "agent-smoke")], issues=[{"number": 5, "title": "Other"}])
        self.assertEqual(run(api), 1)
        [(_, path, payload)] = api.writes()
        self.assertEqual(path, "/repos/owner/repository/issues")
        self.assertEqual(payload["title"], "Required checks differ from the specification")
        self.assertEqual(payload["labels"], ["impl"])
        self.assertIn("- `lint`\n- `platforms (windows-x86_64)`\n", payload["body"])
        self.assertIn("- `agent-smoke`\n", payload["body"])

    def test_ci_2_ruleset_watch_an_open_issue_receives_a_comment_instead(self):
        issues = [
            {"number": 3, "title": ruleset_watch.TITLE, "pull_request": {}},
            {"number": 7, "title": ruleset_watch.TITLE},
        ]
        api = FakeApi([], issues=issues)
        self.assertEqual(run(api), 1)
        [(_, path, payload)] = api.writes()
        self.assertEqual(path, "/repos/owner/repository/issues/7/comments")
        self.assertIn("- `format`\n", payload["body"])

    def test_ci_2_ruleset_watch_never_changes_the_ruleset(self):
        api = FakeApi([status_checks_rule("other")])
        run(api)
        self.assertFalse(any("ruleset" in path or "/rules" in path for method, path, _ in api.writes()))

    def test_ci_2_ruleset_watch_an_http_error_prints_one_error_line_and_fails(self):
        def failing_api(method, path, payload=None):
            raise urllib.error.HTTPError(f"https://api.github.com{path}", 403, "Forbidden", {}, None)

        environment = {"GITHUB_REPOSITORY": "owner/repository", "GITHUB_TOKEN": "token", "GITHUB_RUN_ID": "42"}
        output = io.StringIO()
        with tempfile.TemporaryDirectory() as directory:
            required = pathlib.Path(directory) / "required-checks.txt"
            required.write_text(REQUIRED, encoding="utf-8")
            with mock.patch.object(ruleset_watch, "github_api", return_value=failing_api), \
                    contextlib.redirect_stdout(output):
                status = ruleset_watch.main([str(required)], environment)
        self.assertEqual(status, 1)
        self.assertEqual(
            output.getvalue(),
            "::error title=ruleset-watch::GitHub API request failed: HTTP Error 403: Forbidden\n",
        )


if __name__ == "__main__":
    unittest.main()

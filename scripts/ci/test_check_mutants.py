"""Unit tests of the mutation check and watch (spec/09-continuous-integration.md CI-7.3
`mutants` and CI-7.5 `mutants-full`; T15 of spec/05-engineering-standards.md).

Run: python3 -m unittest discover -s scripts/ci -p 'test_check_mutants.py'

The outcomes fixture has the shape cargo-mutants 27 writes in `outcomes.json`: one outcome per
scenario, the baseline first, each mutant under `scenario.Mutant` with its file, and the outcome in
`summary`.
"""
import json
import pathlib
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import check_mutants  # noqa: E402
import mutants_watch  # noqa: E402

SCOPE = frozenset({"crates/security/src/reads.rs"})


def mutant(file, summary, line=3, name=None):
    """One mutant outcome."""
    return {
        "scenario": {
            "Mutant": {
                "name": name or f"replace body with () in f",
                "package": "menura-security",
                "file": file,
                "function": {"function_name": "f", "return_type": "", "span": {}},
                "span": {"start": {"line": line, "column": 5}, "end": {"line": line, "column": 9}},
                "replacement": "()",
                "genre": "FnValue",
            }
        },
        "summary": summary,
    }


def outcomes(*mutants, baseline="Success"):
    """The text of an `outcomes.json`."""
    return json.dumps({"outcomes": [{"scenario": "Baseline", "summary": baseline}, *mutants]})


class ReadOutcomesTest(unittest.TestCase):
    def test_t15_a_failed_baseline_judges_nothing(self):
        with self.assertRaises(check_mutants.MutantsError):
            check_mutants.read_outcomes(outcomes(baseline="Failure"))

    def test_t15_each_mutant_keeps_its_file_and_outcome(self):
        read = check_mutants.read_outcomes(outcomes(mutant("crates/security/src/reads.rs", "MissedMutant")))
        self.assertEqual([(m.file, m.outcome) for m in read], [("crates/security/src/reads.rs", "MissedMutant")])
        self.assertEqual(read[0].description, "crates/security/src/reads.rs:3:5: replace body with () in f")


class DiffTest(unittest.TestCase):
    def run_diff(self, *mutants):
        return check_mutants.run_diff(check_mutants.read_outcomes(outcomes(*mutants)), SCOPE)

    def test_t15_a_missed_mutant_in_the_scope_fails(self):
        self.assertEqual(self.run_diff(mutant("crates/security/src/reads.rs", "MissedMutant")), 1)

    def test_t15_a_missed_mutant_elsewhere_is_reported_only(self):
        self.assertEqual(self.run_diff(mutant("crates/core/src/lib.rs", "MissedMutant")), 0)

    def test_t15_caught_timed_out_and_unviable_mutants_pass(self):
        file = "crates/security/src/reads.rs"
        self.assertEqual(
            self.run_diff(mutant(file, "CaughtMutant"), mutant(file, "Timeout"), mutant(file, "Unviable")), 0
        )

    def test_ci_7_3_a_run_without_mutants_passes(self):
        self.assertEqual(self.run_diff(), 0)


class ScoreTest(unittest.TestCase):
    def test_t15_the_score_counts_caught_and_timed_out_over_judged_without_unviable(self):
        file = "crates/security/src/reads.rs"
        read = check_mutants.read_outcomes(outcomes(
            mutant(file, "CaughtMutant"), mutant(file, "Timeout"), mutant(file, "MissedMutant"),
            mutant(file, "Unviable"), mutant("crates/core/src/lib.rs", "MissedMutant"),
        ))
        self.assertEqual(check_mutants.score_tenths(read, SCOPE), 666)

    def test_ci_7_5_a_score_below_the_floor_fails_and_writes_the_report(self):
        file = "crates/security/src/reads.rs"
        read = check_mutants.read_outcomes(outcomes(mutant(file, "CaughtMutant"), mutant(file, "MissedMutant")))
        with tempfile.TemporaryDirectory() as directory:
            report = pathlib.Path(directory) / "report.md"
            status = check_mutants.run_full(read, SCOPE, '{"mutation": 50.1}', report, "https://run")
            self.assertEqual(status, 1)
            body = report.read_text(encoding="utf-8")
        self.assertIn("Score: 50.0 %", body)
        self.assertIn("Floor: 50.1 %", body)
        self.assertIn("- `crates/security/src/reads.rs:3:5: replace body with () in f`", body)
        self.assertIn("Run: https://run", body)

    def test_ci_7_5_a_score_at_the_floor_passes(self):
        file = "crates/security/src/reads.rs"
        read = check_mutants.read_outcomes(outcomes(mutant(file, "CaughtMutant"), mutant(file, "MissedMutant")))
        self.assertEqual(check_mutants.run_full(read, SCOPE, '{"mutation": 50.0}', "unused", None), 0)

    def test_t15_a_floor_with_two_decimals_is_refused(self):
        with self.assertRaises(check_mutants.MutantsError):
            check_mutants.read_floor('{"mutation": 50.05}')


class WatchTest(unittest.TestCase):
    def calls(self, issues):
        made = []

        def call(method, path, token, payload=None):
            made.append((method, path, payload))
            if method == "GET":
                return issues
            return {"number": 7, "html_url": "https://issue"}
        return made, call

    def test_ci_7_5_opens_the_issue_when_none_is_open(self):
        made, call = self.calls([{"title": "Other", "number": 1}])
        mutants_watch.post("owner/repository", "token", "body", call)
        self.assertEqual(made[-1][1], "/repos/owner/repository/issues")
        self.assertEqual(made[-1][2]["labels"], ["impl"])
        self.assertEqual(made[-1][2]["title"], "Mutation score below the floor on main")

    def test_ci_7_5_comments_on_the_open_issue(self):
        made, call = self.calls([{"title": "Mutation score below the floor on main", "number": 5}])
        mutants_watch.post("owner/repository", "token", "body", call)
        self.assertEqual(made[-1][1], "/repos/owner/repository/issues/5/comments")

    def test_ci_7_5_a_pull_request_with_the_title_is_not_the_issue(self):
        made, call = self.calls([{"title": "Mutation score below the floor on main", "number": 5, "pull_request": {}}])
        mutants_watch.post("owner/repository", "token", "body", call)
        self.assertEqual(made[-1][1], "/repos/owner/repository/issues")


if __name__ == "__main__":
    unittest.main()

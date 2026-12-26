"""Unit tests of the Apache Ossie watch (OSS-4.1, OSS-4.4), and of the conformance claims (OSS-2.5).

Run: python3 -m unittest discover -s scripts/ci -p 'test_ossie_watch.py'

The OSS-4.1 tests use a fixed fixture commit and never read the repository. The OSS-4.4 test reads
the repository: the tracked commit must be the commit the vendored files record. The OSS-2.5 test
reads the repository too: no Markdown document claims full conformance to an Apache Ossie
interface while `conformance/ossie/expected-failures.yaml` lists a case of its suite.
"""
import json
import pathlib
import re
import subprocess
import sys
import tempfile
import unittest

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import ossie_watch  # noqa: E402

ROOT = pathlib.Path(__file__).resolve().parents[2]
VENDORED = ROOT / "conformance" / "ossie"
SOURCE_COMMIT = re.compile(r"^Commit: ([0-9a-f]{40})\b", re.MULTILINE)
TRACKED = "aa500d37894c3d62c96cdce4192cbecea4d7f06a"
UPSTREAM = {
    "repository": "https://github.com/apache/ossie",
    "tracked_commit": TRACKED,
    "recorded_release": "osi-0.1.1-rc1",
}


def vendored_commits(directory):
    """The commit of each `SOURCE` file under `directory`, by path; None when a file has no `Commit:` line."""
    commits = {}
    for source in sorted(directory.rglob("SOURCE")):
        match = SOURCE_COMMIT.search(source.read_text(encoding="utf-8"))
        commits[source.relative_to(directory).as_posix()] = None if match is None else match.group(1)
    return commits


class OssieWatchTest(unittest.TestCase):
    """OSS-4.1."""

    def test_oss_4_1_reads_the_head_and_the_tags(self):
        listing = (
            "e4f545a\tHEAD\n"
            "bfacc23\trefs/tags/osi-0.1.1-rc1\n"
            "faf5810\trefs/tags/osi-0.1.1-rc1^{}\n"
            "1234567\trefs/tags/other\n"
        )
        self.assertEqual(ossie_watch.parse_ls_remote(listing), ("e4f545a", ["osi-0.1.1-rc1", "other"]))

    def test_oss_4_1_a_final_release_ranks_above_its_candidates(self):
        tags = ["osi-0.1.1-rc1", "osi-0.1.1", "osi-0.1.1-rc2", "osi-0.1.0", "other"]
        self.assertEqual(ossie_watch.latest_release(tags), "osi-0.1.1")

    def test_oss_4_1_versions_compare_as_numbers(self):
        self.assertEqual(ossie_watch.latest_release(["osi-0.9.0", "osi-0.10.0-rc1"]), "osi-0.10.0-rc1")

    def test_oss_4_1_no_change_opens_nothing(self):
        self.assertEqual(ossie_watch.changes(UPSTREAM, TRACKED, "osi-0.1.1-rc1"), [])

    def test_oss_4_1_a_development_change_opens_an_impl_issue_with_the_diff(self):
        [change] = ossie_watch.changes(UPSTREAM, "e4f545a4", "osi-0.1.1-rc1")
        self.assertEqual(change["labels"], ["ossie-watch", "impl"])
        self.assertIn(f"https://github.com/apache/ossie/compare/{TRACKED}...e4f545a4", change["body"])

    def test_oss_4_1_a_release_opens_a_spec_issue_with_the_diff(self):
        [change] = ossie_watch.changes(UPSTREAM, TRACKED, "osi-0.1.1")
        self.assertEqual(change["title"], "Apache Ossie release osi-0.1.1")
        self.assertEqual(change["labels"], ["ossie-watch", "spec"])
        self.assertIn("compare/osi-0.1.1-rc1...osi-0.1.1", change["body"])

    def test_oss_4_1_an_open_issue_is_not_opened_again(self):
        found = ossie_watch.changes(UPSTREAM, "e4f545a4", "osi-0.1.1")
        remaining = ossie_watch.new_changes(found, {"Apache Ossie release osi-0.1.1"})
        self.assertEqual([change["title"] for change in remaining], ["Apache Ossie development line moved past aa500d3"])

    def test_oss_4_1_a_manual_run_replaces_the_recorded_commit(self):
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            upstream_file = root / ossie_watch.UPSTREAM_FILE
            upstream_file.parent.mkdir(parents=True)
            upstream_file.write_text(json.dumps(UPSTREAM), encoding="utf-8")
            upstream = ossie_watch.read_upstream(root, {"RECORDED_COMMIT": "0" * 40, "RECORDED_RELEASE": ""})
        self.assertEqual(upstream["tracked_commit"], "0" * 40)
        self.assertEqual(upstream["recorded_release"], "osi-0.1.1-rc1")


class VendoredCommitTest(unittest.TestCase):
    """OSS-4.4: the tracked commit moves together with the vendored files, in one pull request."""

    def test_oss_4_4_the_recorded_commit_is_the_vendored_one(self):
        tracked = ossie_watch.read_upstream(ROOT, {})["tracked_commit"]
        commits = vendored_commits(VENDORED)
        self.assertTrue(commits, f"no SOURCE file under {VENDORED}")
        for path, commit in commits.items():
            with self.subTest(source=path):
                self.assertIsNotNone(commit, f"{path} has no `Commit:` line with a full commit")
                self.assertEqual(commit, tracked, f"{path} records another commit than upstream.json")


EXPECTED_FAILURES = VENDORED / "expected-failures.yaml"
# The key of an entry of the expected-failure list: `<suite>/<script>` or `<suite>/<script>#<case>`.
EXPECTED_FAILURE_KEY = re.compile(r"^([a-z_]+)/[^\s:]+:\s*$", re.MULTILINE)
# Each Apache Ossie interface by the suite of its cases (CS-4.4) and the words that name it.
INTERFACES = {
    "query": re.compile(r"\blayer[ -]?2\b|\bquery (?:interface|suite)\b", re.IGNORECASE),
    "wide_table": re.compile(r"\blayer[ -]?3\b|\bwide[ _-]table\b", re.IGNORECASE),
}
OSSIE = re.compile(r"\b(?:apache )?ossie\b", re.IGNORECASE)
FULL = re.compile(r"\b(?:full|fully|complete|completely)\b", re.IGNORECASE)
CONFORMANCE = re.compile(r"\b(?:conform|conforms|conformance|conformant|compliance|compliant)\b", re.IGNORECASE)
NEGATION = re.compile(r"\b(?:not|never|no|until|unless|without|once|when|after)\b|n't\b", re.IGNORECASE)
# The specification states the rules and the plan, and the vendored suites are Apache Ossie's own
# files: neither is a claim of the compiler.
UNCLAIMED = ("spec/", "conformance/ossie/")


def failing_suites(text):
    """The suites that have at least one case in the text of an expected-failure list."""
    return {match.group(1) for match in EXPECTED_FAILURE_KEY.finditer(text)}


def claimed_interfaces(line):
    """The suites of the interfaces whose full conformance a line of Markdown claims (OSS-2.5): a
    line that says full and conformance, without a negation or a condition, claims each interface
    it names, or every interface when it names only Apache Ossie."""
    if not (FULL.search(line) and CONFORMANCE.search(line)) or NEGATION.search(line):
        return set()
    named = {suite for suite, words in INTERFACES.items() if words.search(line)}
    if named:
        return named
    return set(INTERFACES) if OSSIE.search(line) else set()


def false_claims(documents, failing):
    """`path:line: text` of each line of `documents` (path to text) that claims full conformance to
    an interface of a suite in `failing`."""
    found = []
    for path, text in sorted(documents.items()):
        for number, line in enumerate(text.splitlines(), start=1):
            if claimed_interfaces(line) & failing:
                found.append(f"{path}:{number}: {line.strip()}")
    return found


def claiming_documents():
    """Every Markdown document of the repository that can claim conformance, by path."""
    listed = subprocess.run(
        ["git", "ls-files", "-z", "*.md"], cwd=ROOT, capture_output=True, check=True, text=True
    ).stdout
    paths = [path for path in listed.split("\0") if path and not path.startswith(UNCLAIMED)]
    return {path: (ROOT / path).read_text(encoding="utf-8") for path in paths}


class ConformanceClaimTest(unittest.TestCase):
    """OSS-2.5."""

    def test_oss_2_5_a_listed_case_makes_its_suite_failing(self):
        text = "# comment\nquery/a04:\n  reason: x\nwide_table/w1#2:\n  fixed_in: \"1.9.0\"\n"
        self.assertEqual(failing_suites(text), {"query", "wide_table"})
        self.assertEqual(failing_suites("# query/not-an-entry:\n"), set())

    def test_oss_2_5_a_line_claims_the_interfaces_it_names(self):
        self.assertEqual(claimed_interfaces("Menura is fully conformant with Apache Ossie Layer 2."), {"query"})
        self.assertEqual(claimed_interfaces("Full conformance to the wide table interface."), {"wide_table"})
        self.assertEqual(claimed_interfaces("Menura fully conforms to Apache Ossie."), {"query", "wide_table"})

    def test_oss_2_5_a_negated_or_conditional_line_claims_nothing(self):
        for line in (
            "Full Layer 2 conformance is not claimed until every Layer 2 suite case passes.",
            "Menura never claims full conformance to Apache Ossie.",
            "Full conformance is claimed once every case passes.",
            "Layer 2 conformance: 12 of 55 cases pass.",
            "The full list of Layer 3 cases.",
        ):
            with self.subTest(line=line):
                self.assertEqual(claimed_interfaces(line), set())

    def test_oss_2_5_a_claim_fails_only_while_its_suite_has_a_listed_case(self):
        documents = {"README.md": "Intro.\nMenura is fully conformant with Apache Ossie Layer 3.\n"}
        self.assertEqual(
            false_claims(documents, {"wide_table"}),
            ["README.md:2: Menura is fully conformant with Apache Ossie Layer 3."],
        )
        self.assertEqual(false_claims(documents, {"query"}), [])

    def test_oss_2_5_no_document_claims_full_conformance_to_a_failing_interface(self):
        failing = failing_suites(EXPECTED_FAILURES.read_text(encoding="utf-8"))
        self.assertEqual(false_claims(claiming_documents(), failing), [])


if __name__ == "__main__":
    unittest.main()

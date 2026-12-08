"""Unit tests of the Apache Ossie watch (OSS-4.1, OSS-4.4).

Run: python3 -m unittest discover -s scripts/ci -p 'test_ossie_watch.py'

The OSS-4.1 tests use a fixed fixture commit and never read the repository. The OSS-4.4 test reads
the repository: the tracked commit must be the commit the vendored files record.
"""
import json
import pathlib
import re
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


if __name__ == "__main__":
    unittest.main()

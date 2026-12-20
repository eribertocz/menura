"""D.06 (#797): the DuckDB archive is used only when its SHA-256 is the pinned one.
Run: python3 -m unittest discover -s scripts/ci -p 'test_fetch_duckdb.py'"""
import hashlib
import io
import pathlib
import sys
import tarfile
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import fetch_duckdb  # noqa: E402


def write_archive(path, members):
    """Writes a gzip-compressed tar at `path` holding `members`, a name → bytes mapping."""
    with tarfile.open(path, "w:gz") as tar:
        for name, data in members.items():
            info = tarfile.TarInfo(name)
            info.size = len(data)
            tar.addfile(info, io.BytesIO(data))


class FetchTest(unittest.TestCase):
    def setUp(self):
        self.scratch = tempfile.TemporaryDirectory()
        self.root = pathlib.Path(self.scratch.name)
        self.archive = self.root / "duckdb.tar.gz"
        write_archive(self.archive, {"libduckdb.so": b"library", "duckdb.h": b"header"})
        digest = hashlib.sha256(self.archive.read_bytes()).hexdigest()
        self.pins = {("Linux", "x86_64"): ("duckdb.tar.gz", digest)}

    def tearDown(self):
        self.scratch.cleanup()

    def fetch(self, archive):
        with mock.patch.dict(fetch_duckdb.ARCHIVES, self.pins, clear=True):
            return fetch_duckdb.fetch(self.root / "out", archive, "Linux", "x86_64")

    def test_d_06_an_archive_with_the_pinned_checksum_is_extracted(self):
        directory = self.fetch(self.archive)
        self.assertEqual((directory / "libduckdb.so").read_bytes(), b"library")

    def test_d_06_an_archive_with_another_checksum_is_refused_before_extraction(self):
        other = self.root / "other.tar.gz"
        write_archive(other, {"libduckdb.so": b"changed", "duckdb.h": b"header"})
        with self.assertRaises(fetch_duckdb.FetchError):
            self.fetch(other)
        self.assertFalse((self.root / "out" / "libduckdb.so").exists())

    def test_d_06_a_platform_without_a_pin_is_refused(self):
        with self.assertRaises(fetch_duckdb.FetchError):
            fetch_duckdb.archive_for("Darwin", "arm64")

    def test_d_06_an_archive_without_the_library_is_refused(self):
        archive = self.root / "empty.tar.gz"
        write_archive(archive, {"duckdb.h": b"header"})
        self.pins[("Linux", "x86_64")] = ("empty.tar.gz", hashlib.sha256(archive.read_bytes()).hexdigest())
        with self.assertRaises(fetch_duckdb.FetchError):
            self.fetch(archive)

    def test_d_06_a_failed_download_is_reported(self):
        failed = mock.Mock(returncode=22, stderr="curl: (22) The requested URL returned error: 403")
        with mock.patch.object(fetch_duckdb.subprocess, "run", return_value=failed) as run:
            with self.assertRaises(fetch_duckdb.FetchError):
                fetch_duckdb.download("https://example.invalid/a.tar.gz", self.root / "a.tar.gz")
        self.assertEqual(run.call_args.args[0][0], "curl")

    def test_d_06_the_pinned_release_archive_matches(self):
        """The archive libduckdb-sys downloaded on this machine, when present, has the pin."""
        found = sorted(pathlib.Path(__file__).resolve().parents[2].glob(
            "target/duckdb-download/x86_64-unknown-linux-gnu/*/duckdb-shared-libs-linux-amd64.tar.gz"))
        if not found:
            self.skipTest("no downloaded archive on this machine")
        name, expected = fetch_duckdb.ARCHIVES[("Linux", "x86_64")]
        self.assertEqual(found[0].name, name)
        self.assertEqual(fetch_duckdb.sha256_of(found[0]), expected)


if __name__ == "__main__":
    unittest.main()

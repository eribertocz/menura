"""Unit tests of the pinned test tools (T17 of spec/05-engineering-standards.md).

Run: python3 -m unittest discover -s scripts/ci -p 'test_fetch_tool.py'

The archives are built here, in the layout of a crates.io `.crate`: a gzip tar with one folder
`<name>-<version>` holding the package.
"""
import hashlib
import io
import pathlib
import sys
import tarfile
import tempfile
import unittest
from unittest import mock

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import fetch_tool  # noqa: E402


def crate(path, members):
    """Writes a gzip tar with `members` (name to bytes) at `path`; returns its SHA-256."""
    with tarfile.open(path, "w:gz") as tar:
        for name, data in members.items():
            info = tarfile.TarInfo(name)
            info.size = len(data)
            tar.addfile(info, io.BytesIO(data))
    return hashlib.sha256(pathlib.Path(path).read_bytes()).hexdigest()


class FetchToolTest(unittest.TestCase):
    def test_t17_every_tool_is_pinned_to_a_version_and_a_sha256(self):
        self.assertEqual(set(fetch_tool.TOOLS), {"cargo-llvm-cov", "cargo-mutants"})
        for version, checksum in fetch_tool.TOOLS.values():
            self.assertRegex(version, r"^\d+\.\d+\.\d+$")
            self.assertRegex(checksum, r"^[0-9a-f]{64}$")

    def test_t17_a_verified_archive_is_extracted(self):
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            archive = root / "tool.crate"
            checksum = crate(archive, {"cargo-demo-1.0.0/Cargo.toml": b"[package]\n"})
            with mock.patch.dict(fetch_tool.TOOLS, {"cargo-demo": ("1.0.0", checksum)}):
                folder = fetch_tool.fetch("cargo-demo", root / "out", archive)
            self.assertTrue((folder / "Cargo.toml").is_file())
            self.assertEqual(folder.name, "cargo-demo-1.0.0")

    def test_t17_an_archive_with_another_checksum_is_refused_before_extraction(self):
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            archive = root / "tool.crate"
            crate(archive, {"cargo-demo-1.0.0/Cargo.toml": b"[package]\n"})
            with mock.patch.dict(fetch_tool.TOOLS, {"cargo-demo": ("1.0.0", "0" * 64)}):
                with self.assertRaises(fetch_tool.FetchError):
                    fetch_tool.fetch("cargo-demo", root / "out", archive)
            self.assertFalse((root / "out" / "cargo-demo-1.0.0").exists())

    def test_t17_an_archive_without_the_package_is_refused(self):
        with tempfile.TemporaryDirectory() as directory:
            root = pathlib.Path(directory)
            archive = root / "tool.crate"
            checksum = crate(archive, {"other/Cargo.toml": b"[package]\n"})
            with mock.patch.dict(fetch_tool.TOOLS, {"cargo-demo": ("1.0.0", checksum)}):
                with self.assertRaises(fetch_tool.FetchError):
                    fetch_tool.fetch("cargo-demo", root / "out", archive)

    def test_t17_an_unpinned_tool_is_refused(self):
        with self.assertRaises(fetch_tool.FetchError):
            fetch_tool.pinned("cargo-other")


if __name__ == "__main__":
    unittest.main()

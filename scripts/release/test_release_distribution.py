"""CI-5: the scripts of the `release-distribution` workflow.
Run: python3 -m unittest discover -s scripts/release -p 'test_release_distribution.py'"""
import json
import pathlib
import re
import sys
import tarfile
import tempfile
import tomllib
import unittest
import zipfile

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import changelog  # noqa: E402
import release_archive  # noqa: E402
import release_bom  # noqa: E402
import release_checksums  # noqa: E402
import release_notices  # noqa: E402
import release_scope  # noqa: E402
import release_sheet  # noqa: E402

ROOT = pathlib.Path(__file__).resolve().parents[2]
WORKFLOWS = ROOT / ".github" / "workflows"


class ScopeTest(unittest.TestCase):
    """CI-5.1: which tags are distributed, and the workspace version check."""

    MANIFEST = '[workspace.package]\nversion = "1.6.0"\n'

    def test_ci_5_1_tags_from_1_6_0_0_are_distributed(self):
        for version in ("1.6.0-0", "1.6.0-rc.1", "1.6.0", "1.6.1", "2.0.0"):
            with self.subTest(version=version):
                self.assertTrue(release_scope.is_distributed(version))

    def test_ci_5_1_earlier_tags_are_not_distributed(self):
        for version in ("1.5.0", "1.5.9", "0.9.0", "1.5.99-rc.1"):
            with self.subTest(version=version):
                self.assertFalse(release_scope.is_distributed(version))

    def test_ci_5_1_a_numeric_pre_release_sorts_before_an_alphanumeric_one(self):
        self.assertLess(release_scope.parse("1.6.0-0"), release_scope.parse("1.6.0-alpha"))
        self.assertLess(release_scope.parse("1.6.0-alpha"), release_scope.parse("1.6.0"))

    def test_ci_5_1_a_distributed_tag_must_match_the_workspace_version(self):
        self.assertEqual(release_scope.scope("v1.6.0", self.MANIFEST), ("1.6.0", True))
        with self.assertRaises(release_scope.ScopeError):
            release_scope.scope("v1.6.1", self.MANIFEST)

    def test_ci_5_1_an_earlier_tag_ends_without_checking_the_workspace(self):
        self.assertEqual(release_scope.scope("v1.5.0", self.MANIFEST), ("1.5.0", False))

    def test_ci_5_1_a_tag_that_is_not_v_and_a_version_is_refused(self):
        for tag in ("1.6.0", "v1.6", "vnext"):
            with self.subTest(tag=tag), self.assertRaises(release_scope.ScopeError):
                release_scope.scope(tag, self.MANIFEST)


class ArchiveTest(unittest.TestCase):
    """CI-5.2: the archive layout."""

    def stage(self, folder, platform):
        for name, is_program in release_archive.entries(platform):
            (folder / name).write_bytes(b"program" if is_program else b"text")

    def test_ci_5_2_a_tar_archive_holds_exactly_the_four_files_at_its_root(self):
        with tempfile.TemporaryDirectory() as scratch:
            folder = pathlib.Path(scratch)
            self.stage(folder, "linux-x86-64")
            (folder / "semantic-compiler").write_bytes(b"alias")
            path = release_archive.pack("linux-x86-64", "1.6.0", folder, folder / "out")
            self.assertEqual(path.name, "menura-1.6.0-linux-x86-64.tar.gz")
            with tarfile.open(path) as archive:
                members = {member.name: member.mode for member in archive.getmembers()}
            self.assertEqual(members, {"menura": 0o755, "menura-mcp": 0o755, "LICENSE": 0o644, "NOTICES": 0o644})

    def test_ci_5_2_the_windows_archive_is_a_zip_with_exe_programs(self):
        with tempfile.TemporaryDirectory() as scratch:
            folder = pathlib.Path(scratch)
            self.stage(folder, "windows-x86-64")
            path = release_archive.pack("windows-x86-64", "1.6.0", folder, folder / "out")
            with zipfile.ZipFile(path) as archive:
                self.assertEqual(sorted(archive.namelist()), ["LICENSE", "NOTICES", "menura-mcp.exe", "menura.exe"])

    def test_ci_5_2_the_same_files_give_the_same_archive(self):
        with tempfile.TemporaryDirectory() as scratch:
            folder = pathlib.Path(scratch)
            self.stage(folder, "macos-arm64")
            first = release_archive.pack("macos-arm64", "1.6.0", folder, folder / "a").read_bytes()
            second = release_archive.pack("macos-arm64", "1.6.0", folder, folder / "b").read_bytes()
            self.assertEqual(first, second)

    def test_ci_5_2_a_missing_file_or_platform_is_refused(self):
        with tempfile.TemporaryDirectory() as scratch:
            with self.assertRaises(release_archive.ArchiveError):
                release_archive.pack("linux-x86-64", "1.6.0", scratch, scratch)
            with self.assertRaises(release_archive.ArchiveError):
                release_archive.archive_name("freebsd-x86-64", "1.6.0")


class StaticLinkTest(unittest.TestCase):
    """CI-5.2, DLV-2.3, DLV-2.4: the Linux programs are statically linked, in every wording of `file`."""

    STATIC = (
        "ELF 64-bit LSB executable, ARM aarch64, version 1 (SYSV), statically linked, stripped",
        "ELF 64-bit LSB pie executable, x86-64, version 1 (SYSV), static-pie linked, stripped",
        "ELF 64-bit LSB executable, x86-64, version 1 (SYSV), statically linked, "
        "BuildID[sha1]=0123456789abcdef, not stripped",
    )
    DYNAMIC = (
        "ELF 64-bit LSB pie executable, x86-64, version 1 (SYSV), dynamically linked, "
        "interpreter /lib64/ld-linux-x86-64.so.2, for GNU/Linux 3.2.0, stripped",
        "ELF 64-bit LSB executable, ARM aarch64, version 1 (SYSV), dynamically linked, "
        "interpreter /lib/ld-musl-aarch64.so.1, stripped",
        "ELF 64-bit LSB pie executable, x86-64, version 1 (SYSV), dynamically linked, stripped",
        "ELF 64-bit LSB shared object, x86-64, version 1 (SYSV), statically linked, "
        "interpreter /lib64/ld-linux-x86-64.so.2, stripped",
        "Mach-O 64-bit executable arm64",
        "",
    )

    def test_dlv_2_3_every_wording_of_a_static_executable_is_accepted(self):
        for description in self.STATIC:
            with self.subTest(description=description):
                self.assertTrue(release_archive.is_statically_linked(description))

    def test_dlv_2_4_a_dynamically_linked_program_is_refused(self):
        for description in self.DYNAMIC:
            with self.subTest(description=description):
                self.assertFalse(release_archive.is_statically_linked(description))


class BomTest(unittest.TestCase):
    """CI-5.3: the joined bill of materials."""

    @staticmethod
    def document(program, crate, dependencies):
        root = f"path+file:///build/crates/{crate}#{crate}@1.6.0"
        return {
            "specVersion": "1.5",
            "metadata": {
                "tools": [{"name": "cargo-cyclonedx", "version": "0.5.10"}],
                "component": {"name": program, "version": "1.6.0", "bom-ref": root,
                              "licenses": [{"expression": "Apache-2.0"}]},
            },
            "components": [
                {"type": "library", "name": name, "version": "1.0.0", "purl": f"pkg:cargo/{name}@1.0.0?x=y",
                 "bom-ref": f"registry+https://index#{name}@1.0.0", "licenses": [{"expression": "MIT"}]}
                for name in dependencies
            ],
            "dependencies": [{"ref": root, "dependsOn": [f"registry+https://index#{name}@1.0.0" for name in dependencies]}],
        }

    def joined(self):
        return release_bom.join("1.6.0", "linux-x86-64", [
            self.document("menura", "menura-cli", ["serde", "jiff"]),
            self.document("menura-mcp", "menura-mcp", ["serde"]),
        ])

    def test_ci_5_3_the_root_is_menura_and_the_programs_are_components(self):
        bom = self.joined()
        self.assertEqual(bom["specVersion"], "1.5")
        self.assertEqual(bom["metadata"]["component"]["name"], "menura")
        self.assertEqual(bom["metadata"]["component"]["version"], "1.6.0")
        names = [component["name"] for component in bom["components"]]
        self.assertEqual(sorted(names), ["jiff", "menura", "menura-mcp", "serde"])

    def test_ci_5_3_every_crate_has_its_package_url_and_license(self):
        for component in self.joined()["components"]:
            self.assertTrue(component["licenses"])
            self.assertRegex(component["purl"], r"^pkg:cargo/[a-z-]+@[0-9.]+$")

    def test_ci_5_3_the_dependency_relations_hold_no_build_machine_path(self):
        bom = self.joined()
        self.assertNotIn("/build/", json.dumps(bom))
        relations = {relation["ref"]: relation["dependsOn"] for relation in bom["dependencies"]}
        self.assertEqual(relations["pkg:cargo/menura-cli@1.6.0#menura"], ["pkg:cargo/jiff@1.0.0", "pkg:cargo/serde@1.0.0"])

    def test_ci_5_3_the_same_inputs_give_the_same_document(self):
        self.assertEqual(json.dumps(self.joined()), json.dumps(self.joined()))

    def test_ci_5_3_a_crate_without_license_or_another_version_is_refused(self):
        document = self.document("menura", "menura-cli", ["serde"])
        document["components"][0]["licenses"] = []
        with self.assertRaises(release_bom.BomError):
            release_bom.join("1.6.0", "linux-x86-64", [document, self.document("menura-mcp", "menura-mcp", [])])
        old = self.document("menura", "menura-cli", [])
        old["specVersion"] = "1.4"
        with self.assertRaises(release_bom.BomError):
            release_bom.join("1.6.0", "linux-x86-64", [old, self.document("menura-mcp", "menura-mcp", [])])


class NoticesTest(unittest.TestCase):
    """CI-5.2: the notices file lists each license text once with the crates using it."""

    def test_ci_5_2_each_license_text_appears_once_with_its_crates(self):
        def entry(name):
            return {"id": "MIT", "text": "MIT text", "used_by": [{"crate": {"name": name, "version": "1.0.0"}}]}
        text = release_notices.render([{"licenses": [entry("serde")]}, {"licenses": [entry("jiff")]}])
        self.assertEqual(text.count("MIT text"), 1)
        self.assertIn("  - jiff 1.0.0\n  - serde 1.0.0\n", text)

    def test_ci_5_2_a_license_without_text_is_refused(self):
        with self.assertRaises(release_notices.NoticesError):
            release_notices.render([{"licenses": [{"id": "MIT", "text": "", "used_by": []}]}])


class ChecksumsTest(unittest.TestCase):
    """CI-5.6: the checksums file."""

    def test_ci_5_6_lines_are_sorted_in_byte_order_without_bundles_or_itself(self):
        with tempfile.TemporaryDirectory() as scratch:
            folder = pathlib.Path(scratch)
            for name in ("menura-1.6.0-release.json", "menura-1.6.0-linux-x86-64.tar.gz",
                         "menura-1.6.0-cp310-abi3-win_amd64.whl", "menura-1.6.0-release.json.sigstore.json",
                         "menura-1.6.0-sha256sums.txt", "Z.txt"):
                (folder / name).write_bytes(name.encode())
            lines = release_checksums.render("1.6.0", folder).splitlines()
            names = [line.split("  ", 1)[1] for line in lines]
            self.assertEqual(names, ["Z.txt", "menura-1.6.0-cp310-abi3-win_amd64.whl",
                                     "menura-1.6.0-linux-x86-64.tar.gz", "menura-1.6.0-release.json"])
            for line in lines:
                self.assertRegex(line, r"^[0-9a-f]{64}  \S+$")

    def test_ci_5_9_verify_refuses_a_changed_file(self):
        with tempfile.TemporaryDirectory() as scratch:
            folder = pathlib.Path(scratch)
            (folder / "a.zip").write_bytes(b"a")
            checksums = release_checksums.write("1.6.0", folder)
            release_checksums.verify(checksums, folder)
            (folder / "a.zip").write_bytes(b"b")
            with self.assertRaises(release_checksums.ChecksumsError):
                release_checksums.verify(checksums, folder)


class SheetTest(unittest.TestCase):
    """CI-5.5: the release sheet, from the repository's own files."""

    def test_ci_5_5_the_sheet_has_the_fixed_fields_and_lists_archives_and_boms_only(self):
        with tempfile.TemporaryDirectory() as scratch:
            folder = pathlib.Path(scratch)
            for name in ("menura-1.6.0-linux-x86-64.tar.gz", "menura-1.6.0-linux-x86-64.cdx.json",
                         "menura-1.6.0-cp310-abi3-manylinux_2_17_x86_64.whl"):
                (folder / name).write_bytes(b"x")
            sheet = release_sheet.sheet("1.6.0", "0" * 40, "https://github.com/owner/menura", ROOT, folder,
                                        {"memory_mib": 21, "disk_mib": 24})
        self.assertEqual([entry["name"] for entry in sheet["files"]],
                         ["menura-1.6.0-linux-x86-64.cdx.json", "menura-1.6.0-linux-x86-64.tar.gz"])
        self.assertEqual(sheet["platforms"], ["linux-x86-64"])
        self.assertEqual(sheet["commands"], {"version": ["--version"]})
        self.assertEqual([code["code"] for code in sheet["exit_codes"]], [0, 1, 2])
        self.assertEqual(sheet["upgrade"]["reads_state_from"], ">=1.6.0")
        self.assertEqual(sheet["source"]["release_workflow"], ".github/workflows/release-distribution.yml")
        self.assertTrue((ROOT / sheet["source"]["release_workflow"]).is_file())
        names = [entry["name"] for entry in sheet["provides"]]
        self.assertIn("menura.query", names)
        self.assertIn("menura.compiled_plan", names)
        for entry in sheet["provides"]:
            self.assertRegex(entry["version"], r"^\d+\.\d+\.\d+$")

    def test_ci_5_5_fixed_advisories_come_from_the_version_section_of_the_changelog(self):
        with tempfile.TemporaryDirectory() as scratch:
            folder = pathlib.Path(scratch)
            (folder / "CHANGELOG.md").write_text(
                "# Changelog\n\n## [1.6.1] - 2027-01-02\n\n### Security\n\n- Fixes GHSA-2345-6789-cfgh: x\n\n"
                "## [1.6.0] - 2026-12-25\n\n- Fixes GHSA-jjjj-mmmm-pppp: y\n", encoding="utf-8")
            self.assertEqual(release_sheet.fixed_advisories(folder, "1.6.1"), ["GHSA-2345-6789-cfgh"])
            self.assertEqual(release_sheet.fixed_advisories(folder, "1.7.0"), [])


class ChangelogTest(unittest.TestCase):
    """#797: the changelog section is grouped by Conventional Commit type."""

    def test_the_section_groups_subjects_by_type(self):
        text = changelog.section("1.6.0 - 2026-12-25", [
            "feat(cli): print the version (#880)", "fix: a bug (#1)", "spec(ci): a rule (#2)", "merge things"])
        self.assertTrue(text.startswith("## [1.6.0] - 2026-12-25\n"))
        self.assertIn("### Added\n\n- **cli**: print the version (#880)\n", text)
        self.assertIn("### Fixed\n\n- a bug (#1)\n", text)
        self.assertIn("### Other\n\n- merge things\n", text)

    def test_prepend_replaces_the_unreleased_section(self):
        with tempfile.TemporaryDirectory() as scratch:
            path = pathlib.Path(scratch) / "CHANGELOG.md"
            path.write_text("# Changelog\n\n## [Unreleased]\n\n- old\n\n## [1.5.0]\n\n- x\n", encoding="utf-8")
            changelog.prepend(path, "## [1.6.0] - 2026-12-25\n\n- new\n")
            self.assertEqual(path.read_text(encoding="utf-8"),
                             "# Changelog\n\n## [1.6.0] - 2026-12-25\n\n- new\n\n## [1.5.0]\n\n- x\n")


class ToolchainTest(unittest.TestCase):
    """#797: rust-toolchain.toml, the workspace `rust-version` and every workflow agree."""

    def test_the_pinned_toolchain_is_the_same_everywhere(self):
        channel = tomllib.loads((ROOT / "rust-toolchain.toml").read_text(encoding="utf-8"))["toolchain"]["channel"]
        workspace = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["workspace"]["package"]
        self.assertEqual(workspace["rust-version"], channel)
        for workflow in sorted(WORKFLOWS.glob("*.yml")):
            for pinned in re.findall(r'RUST_TOOLCHAIN: "([^"]+)"', workflow.read_text(encoding="utf-8")):
                with self.subTest(workflow=workflow.name):
                    self.assertEqual(pinned, channel)


if __name__ == "__main__":
    unittest.main()

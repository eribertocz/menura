"""CI-5.5: `menura-<version>-release.json`, the release sheet of C6 1.0 (DLV-5), generated from
the tag's files and the built release files, never written by hand.

Usage: python3 -I scripts/release/release_sheet.py <version> <commit> <repository URL>
       <checkout> <release directory> <resources.json> <output directory>

`<release directory>` holds the archives and bills of materials; `<resources.json>` is what
release_resources.py measured.
"""
import json
import pathlib
import re
import sys

sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import release_archive  # noqa: E402
import release_checksums  # noqa: E402

# The workflow that signs the release files (C6 DLV-4.3).
RELEASE_WORKFLOW = ".github/workflows/release-distribution.yml"

# The exit codes of `menura` (ARC-5.4).
EXIT_CODES = [
    {"code": 0, "meaning": "The output document is neither a compile error nor a validation report with errors"},
    {"code": 1, "meaning": "The output document is a compile error or a validation report with at least one error"},
    {"code": 2, "meaning": "The command cannot run: a usage error, an input file that cannot be read, or an output that cannot be written"},
]

# A row of the contracts table of spec/contracts/README.md: its `contract` value.
CONTRACT_ROW = re.compile(r"^\| [^|]+ \| `(menura\.[a-z_]+)` \|")

# A version heading of CHANGELOG.md, and an advisory identifier under it.
VERSION_HEADING = re.compile(r"^## \[?(?P<version>[^\]\s]+)\]?")
ADVISORY = re.compile(r"\b(GHSA(?:-[23456789cfghjmpqrvwx]{4}){3}|CVE-\d{4}-\d{4,})\b")


class SheetError(Exception):
    """The sheet cannot be generated from the files given."""


def sheet_name(version):
    """`menura-<version>-release.json` (CI-5.5)."""
    return f"menura-{version}-release.json"


def provides(checkout):
    """The Menura contracts of the tag, by name, with the version of each schema's `$id`
    (CI-5.5): the rows of the table of spec/contracts/README.md."""
    contracts = pathlib.Path(checkout) / "spec" / "contracts"
    entries = []
    for line in (contracts / "README.md").read_text(encoding="utf-8").splitlines():
        match = CONTRACT_ROW.match(line)
        if not match:
            continue
        name = match.group(1)
        schema = contracts / "schemas" / f"{name.removeprefix('menura.').replace('_', '-')}.schema.json"
        identifier = json.loads(schema.read_text(encoding="utf-8")).get("$id", "")
        entries.append({"name": name, "version": identifier.rsplit("/", 1)[-1]})
    if not entries:
        raise SheetError("spec/contracts/README.md lists no contract")
    return sorted(entries, key=lambda entry: entry["name"])


def fixed_advisories(checkout, version):
    """The advisory identifiers of the version's section of CHANGELOG.md (DLV-13.3)."""
    path = pathlib.Path(checkout) / "CHANGELOG.md"
    found, inside = [], False
    for line in path.read_text(encoding="utf-8").splitlines():
        heading = VERSION_HEADING.match(line)
        if heading:
            inside = heading.group("version") == version
            continue
        if inside:
            found.extend(identifier for identifier in ADVISORY.findall(line) if identifier not in found)
    return found


def release_files(version, directory):
    """The archives and bills of materials of `directory`, as `files` entries (DLV-5.4)."""
    entries = []
    for platform in release_archive.PLATFORMS:
        for name, role in (
            (release_archive.archive_name(platform, version), "archive"),
            (f"menura-{version}-{platform}.cdx.json", "bill_of_materials"),
        ):
            path = pathlib.Path(directory) / name
            if path.is_file():
                entries.append({
                    "name": name,
                    "role": role,
                    "platform": platform,
                    "sha256": release_checksums.sha256_of(path),
                    "size": path.stat().st_size,
                })
    return sorted(entries, key=lambda entry: entry["name"].encode("utf-8"))


def platforms_of(files):
    """The platforms with an archive, in the order of DLV-2.2."""
    present = {entry["platform"] for entry in files if entry["role"] == "archive"}
    return [platform for platform in release_archive.PLATFORMS if platform in present]


def sheet(version, commit, repository, checkout, directory, resources):
    """The release sheet (CI-5.5)."""
    files = release_files(version, directory)
    platforms = platforms_of(files)
    if not platforms:
        raise SheetError(f"{directory} holds no archive of version {version}")
    return {
        "delivery_contract": "1.0",
        "module": "menura",
        "version": version,
        "kind": "tool",
        "source": {
            "repository": repository,
            "tag": f"v{version}",
            "commit": commit,
            "release_workflow": RELEASE_WORKFLOW,
        },
        "platforms": platforms,
        "files": files,
        "programs": [{"name": "menura", "role": "main"}, {"name": "menura-mcp", "role": "mcp"}],
        "commands": {"version": ["--version"]},
        "configuration": None,
        "exit_codes": EXIT_CODES,
        "state": [],
        "backup": {"method": "none"},
        "upgrade": {
            "reads_state_from": f">={version}",
            "migration": "none",
            "downgrade": "supported",
            "configuration_changes": [],
        },
        "accepts": [],
        "provides": provides(checkout),
        "resources": resources,
        "identity": None,
        "advisories": f"{repository}/security/advisories",
        "fixes_advisories": fixed_advisories(checkout, version),
    }


def main(arguments):
    if len(arguments) != 7:
        print(__doc__.split("Usage:")[1], file=sys.stderr)
        return 2
    version, commit, repository, checkout, directory, resources_file, output = arguments
    try:
        resources = json.loads(pathlib.Path(resources_file).read_text(encoding="utf-8"))
        document = sheet(version, commit, repository, checkout, directory, resources)
    except (SheetError, KeyError, OSError, ValueError) as error:
        print(f"release_sheet: {error}", file=sys.stderr)
        return 1
    destination = pathlib.Path(output) / sheet_name(version)
    destination.write_text(json.dumps(document, indent=2, ensure_ascii=False) + "\n", encoding="utf-8")
    print(destination)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

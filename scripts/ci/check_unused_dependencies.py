"""Unused dependency check (A1, S6-S8): every declared dependency of a workspace crate is used.

Reads `cargo metadata` and, for every workspace crate, looks for the library name of each declared
dependency as a whole word in the crate's Rust sources: a normal or build dependency in `src/` and
`build.rs`, a dev dependency anywhere in the crate. A dependency whose name never appears is
unused and fails the check, so the dependency graph lists only edges the code needs. A dependency
used without naming it in Rust code is listed in ALLOWED with the reason.

Usage: python3 scripts/ci/check_unused_dependencies.py [metadata.json]
Without an argument, runs `cargo metadata --format-version 1 --no-deps`.
"""
import json
import pathlib
import re
import subprocess
import sys

# (crate, dependency) pairs used without naming the dependency in Rust code, with the reason.
ALLOWED = {}

SOURCE_DIRECTORY = "src"
BUILD_SCRIPT = "build.rs"


def library_name(dependency):
    """The name the dependency is used under in Rust code: its rename, else its name with `_` for `-`."""
    return (dependency.get("rename") or dependency["name"]).replace("-", "_")


def rust_files(root, dependency_kind):
    """The Rust files where a dependency of the given kind may be used."""
    if dependency_kind == "dev":
        return sorted(root.rglob("*.rs"))
    files = sorted((root / SOURCE_DIRECTORY).rglob("*.rs"))
    build_script = root / BUILD_SCRIPT
    return files + [build_script] if build_script.is_file() else files


def is_used(name, files, read):
    """True when the library name appears as a whole word in one of the files."""
    pattern = re.compile(rf"\b{re.escape(name)}\b")
    return any(pattern.search(read(path)) for path in files)


def find_unused(document, read=lambda path: path.read_text(encoding="utf-8")):
    """Every unused dependency of the workspace crates, as readable lines."""
    members = set(document["workspace_members"])
    unused = []
    for package in sorted(document["packages"], key=lambda package: package["name"]):
        if package["id"] not in members:
            continue
        root = pathlib.Path(package["manifest_path"]).parent
        for dependency in package["dependencies"]:
            if (package["name"], dependency["name"]) in ALLOWED:
                continue
            files = rust_files(root, dependency.get("kind"))
            if not is_used(library_name(dependency), files, read):
                kind = dependency.get("kind") or "normal"
                unused.append(f"`{package['name']}` declares the {kind} dependency `{dependency['name']}` but never uses it")
    return unused


def read_metadata(arguments):
    """The metadata document, from a file argument or from `cargo metadata`."""
    if arguments:
        return json.loads(pathlib.Path(arguments[0]).read_text(encoding="utf-8"))
    output = subprocess.run(
        ["cargo", "metadata", "--format-version", "1", "--no-deps"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    return json.loads(output)


def main():
    unused = find_unused(read_metadata(sys.argv[1:]))
    for line in unused:
        print(f"::error title=unused-dependency::{line}")
    print(f"{len(unused)} unused dependenc{'y' if len(unused) == 1 else 'ies'}.")
    sys.exit(1 if unused else 0)


if __name__ == "__main__":
    main()

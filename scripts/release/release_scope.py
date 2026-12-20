"""CI-5.1: whether `release-distribution` works for a tag, and the version it builds.

A tag `v<version>` is distributed when its version is `1.6.0-0` or later by Semantic Versioning
precedence; an earlier tag ends the workflow without attaching anything. A distributed tag
fails unless the workspace version (`Cargo.toml`, `[workspace.package]`) is its version.

Usage: python3 -I scripts/release/release_scope.py <tag> <Cargo.toml>
Writes `version=<version>` and `distribute=true|false` to `$GITHUB_OUTPUT` and standard output.
"""
import os
import re
import sys
import tomllib

# The first version that is distributed (CI-5.1).
FIRST_DISTRIBUTED = "1.6.0-0"

SEMVER = re.compile(
    r"^(0|[1-9]\d*)\.(0|[1-9]\d*)\.(0|[1-9]\d*)"
    r"(?:-((?:0|[1-9]\d*|\d*[A-Za-z-][0-9A-Za-z-]*)(?:\.(?:0|[1-9]\d*|\d*[A-Za-z-][0-9A-Za-z-]*))*))?"
    r"(?:\+[0-9A-Za-z-]+(?:\.[0-9A-Za-z-]+)*)?$"
)


class ScopeError(Exception):
    """The tag cannot be distributed as it is."""


def parse(version):
    """The precedence key of a Semantic Versioning 2.0 version, or a ScopeError."""
    match = SEMVER.match(version)
    if not match:
        raise ScopeError(f"`{version}` is not a Semantic Versioning 2.0 version")
    core = tuple(int(part) for part in match.group(1, 2, 3))
    if match.group(4) is None:
        # A release has higher precedence than any of its pre-releases.
        return core, (1,)
    identifiers = tuple(
        (0, int(part), "") if part.isdigit() else (1, 0, part) for part in match.group(4).split(".")
    )
    return core, (0, identifiers)


def version_of_tag(tag):
    """The version of a tag `v<version>`, or a ScopeError."""
    if not tag.startswith("v"):
        raise ScopeError(f"tag `{tag}` does not start with `v`")
    version = tag[1:]
    parse(version)
    return version


def is_distributed(version):
    """Whether `version` is `1.6.0-0` or later by Semantic Versioning precedence (CI-5.1)."""
    return parse(version) >= parse(FIRST_DISTRIBUTED)


def workspace_version(cargo_toml_text):
    """The `[workspace.package]` version of a workspace manifest."""
    try:
        return tomllib.loads(cargo_toml_text)["workspace"]["package"]["version"]
    except (tomllib.TOMLDecodeError, KeyError) as error:
        raise ScopeError(f"Cargo.toml has no [workspace.package] version: {error}") from None


def scope(tag, cargo_toml_text):
    """The version of `tag` and whether it is distributed; a ScopeError when a distributed tag
    does not match the workspace version."""
    version = version_of_tag(tag)
    distributed = is_distributed(version)
    if distributed:
        declared = workspace_version(cargo_toml_text)
        if declared != version:
            raise ScopeError(f"the workspace version is {declared}, the tag's is {version}")
    return version, distributed


def main(arguments):
    if len(arguments) != 2:
        print("usage: release_scope.py <tag> <Cargo.toml>", file=sys.stderr)
        return 2
    with open(arguments[1], encoding="utf-8") as manifest:
        text = manifest.read()
    try:
        version, distributed = scope(arguments[0], text)
    except ScopeError as error:
        print(f"release_scope: {error}", file=sys.stderr)
        return 1
    lines = f"version={version}\ndistribute={'true' if distributed else 'false'}\n"
    sys.stdout.write(lines)
    if os.environ.get("GITHUB_OUTPUT"):
        with open(os.environ["GITHUB_OUTPUT"], "a", encoding="utf-8") as output:
            output.write(lines)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

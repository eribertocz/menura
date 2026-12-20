"""CI-5.2: `NOTICES`, the third-party notices: the license texts of every crate linked into `menura` and
`menura-mcp`.

`cargo-about`, pinned in the workflow, finds each crate's license texts from `Cargo.lock` for
the archive's target and writes them as JSON, one document per program. This module writes them
as one plain-text file: each distinct license text once, preceded by the crates that use it,
in a fixed order. It adds no license and changes no text.

Usage: python3 -I scripts/release/release_notices.py <menura.json> <menura-mcp.json> <output>
"""
import json
import pathlib
import sys

HEADER = """Third-party notices for Menura

`menura` and `menura-mcp` are distributed under the Apache License 2.0 (the file LICENSE).
They contain the following crates, distributed under the licenses below.
"""

# The line between two license sections.
SEPARATOR = "\n" + "=" * 78 + "\n"


class NoticesError(Exception):
    """The documents of the tool cannot be joined."""


def sections(documents):
    """Each distinct license text, by (license identifier, text), with the crates using it."""
    found = {}
    for document in documents:
        for license_entry in document.get("licenses", []):
            text = license_entry.get("text", "").strip()
            if not text:
                raise NoticesError(f"license {license_entry.get('id')} has no text")
            users = found.setdefault((license_entry["id"], text), set())
            for user in license_entry.get("used_by", []):
                crate = user["crate"]
                users.add(f"{crate['name']} {crate['version']}")
    if not found:
        raise NoticesError("the documents list no license")
    return found


def render(documents):
    """The notices text of `documents`, the JSON documents of `cargo-about`."""
    parts = [HEADER]
    for (identifier, text), users in sorted(sections(documents).items()):
        crates = "\n".join(f"  - {user}" for user in sorted(users))
        parts.append(f"{SEPARATOR}\n{identifier}, used by:\n{crates}\n\n{text}\n")
    return "".join(parts)


def main(arguments):
    if len(arguments) != 3:
        print(__doc__.split("Usage:")[1], file=sys.stderr)
        return 2
    try:
        documents = [json.loads(pathlib.Path(path).read_text(encoding="utf-8")) for path in arguments[:2]]
        text = render(documents)
    except (NoticesError, KeyError, OSError, ValueError) as error:
        print(f"release_notices: {error}", file=sys.stderr)
        return 1
    pathlib.Path(arguments[2]).write_text(text, encoding="utf-8", newline="\n")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

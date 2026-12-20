"""#797: the section of CHANGELOG.md for one version, generated from the Conventional Commits
subjects between two references (WF-6: every commit subject is a Conventional Commit).

Usage: python3 -I scripts/release/changelog.py <heading> <from> <to> [--prepend CHANGELOG.md]

`<heading>` is the version and its date, such as `1.6.0 - 2026-12-25`, or `Unreleased`. Without
`--prepend` the section is written to standard output; with it, the section replaces the
`Unreleased` section of the file, or is inserted before the first version section. A security
advisory a version fixes is written in its section as `- Fixes GHSA-xxxx-xxxx-xxxx: <summary>`
under "Security"; the release sheet reads it from there (CI-5.5, DLV-13.3).
"""
import pathlib
import re
import subprocess
import sys

# The groups of the section, in order, and the commit types each one takes.
GROUPS = (
    ("Added", ("feat",)),
    ("Fixed", ("fix",)),
    ("Security", ("security",)),
    ("Performance", ("perf",)),
    ("Specification", ("spec",)),
    ("Maintenance", ("ci", "build", "chore", "refactor", "test", "docs", "style", "revert")),
)

SUBJECT = re.compile(r"^(?P<type>[a-z]+)(?:\((?P<scope>[^)]+)\))?!?: (?P<summary>.+)$")


def subjects(start, end):
    """The commit subjects of `start..end`, oldest first, without merge commits."""
    completed = subprocess.run(
        ["git", "log", "--no-merges", "--reverse", "--format=%s", f"{start}..{end}"],
        capture_output=True, text=True, check=True,
    )
    return [line for line in completed.stdout.splitlines() if line.strip()]


def section(heading, lines):
    """The Markdown section of `heading` from the commit subjects `lines`."""
    grouped = {name: [] for name, _ in GROUPS}
    other = []
    for line in lines:
        match = SUBJECT.match(line)
        group = next((name for name, types in GROUPS if match and match.group("type") in types), None)
        if group is None:
            other.append(line)
            continue
        scope = f"**{match.group('scope')}**: " if match.group("scope") else ""
        grouped[group].append(f"{scope}{match.group('summary')}")
    title = heading if heading == "Unreleased" else heading.split(" ", 1)[0]
    date = "" if heading == "Unreleased" else heading[len(title):]
    parts = [f"## [{title}]{date}\n"]
    for name, _ in GROUPS:
        if grouped[name]:
            parts.append(f"\n### {name}\n\n" + "".join(f"- {entry}\n" for entry in grouped[name]))
    if other:
        parts.append("\n### Other\n\n" + "".join(f"- {entry}\n" for entry in other))
    return "".join(parts)


def prepend(path, text):
    """Puts `text` in place of the `Unreleased` section of `path`, or before its first version
    section, or at its end."""
    content = pathlib.Path(path).read_text(encoding="utf-8")
    sections = re.split(r"(?m)^(?=## \[)", content)
    head, rest = sections[0], sections[1:]
    if rest and rest[0].startswith("## [Unreleased]"):
        rest = rest[1:]
    pathlib.Path(path).write_text(head + text + "\n" + "".join(rest), encoding="utf-8", newline="\n")


def main(arguments):
    if len(arguments) not in (3, 5) or (len(arguments) == 5 and arguments[3] != "--prepend"):
        print(__doc__.split("Usage:")[1], file=sys.stderr)
        return 2
    text = section(arguments[0], subjects(arguments[1], arguments[2]))
    if len(arguments) == 5:
        prepend(arguments[4], text)
    else:
        sys.stdout.write(text)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

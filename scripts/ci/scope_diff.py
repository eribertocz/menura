"""The diff of a pull request restricted to the files of the mutation scope (spec/05-engineering-
standards.md T15, spec/09-continuous-integration.md CI-7.3).

The pull-request `mutants` job runs `cargo mutants --in-diff` on this restricted diff, so that only
the changed code inside the mutation scope, the security scope of T14, is mutated.

A unified diff of `git diff` is a run of file sections, each starting with a `diff --git a/<old>
b/<new>` line. A section is kept when its new path is in the scope, or, for a deleted file, its old
path.

Usage: python3 scripts/ci/scope_diff.py <diff> <restricted-diff> [repository-root]
Writes the restricted diff, possibly empty, and prints how many files it keeps.
"""
import pathlib
import sys

# `python3 -I` leaves the script's directory off the import path; the scope is its neighbor.
sys.path.insert(0, str(pathlib.Path(__file__).resolve().parent))

import security_scope  # noqa: E402

SECTION_START = "diff --git "
DELETED_FILE = "+++ /dev/null"


def sections(text):
    """The file sections of the diff `text`, in order, each with its line endings."""
    found = []
    for line in text.splitlines(keepends=True):
        if line.startswith(SECTION_START) or not found:
            found.append([line])
        else:
            found[-1].append(line)
    return ["".join(section) for section in found]


def section_path(section):
    """The path a file section changes: the new path, or the old path of a deleted file; `None`
    for text before the first section."""
    first, _, rest = section.partition("\n")
    if not first.startswith(SECTION_START):
        return None
    for line in rest.splitlines():
        if line.startswith("+++ b/"):
            return line[len("+++ b/"):]
        if line.startswith(DELETED_FILE):
            break
        if line.startswith("@@"):
            break
    for line in rest.splitlines():
        if line.startswith("--- a/"):
            return line[len("--- a/"):]
    return None


def restrict(text, scope):
    """The sections of the diff `text` whose path is in `scope`, in order."""
    return "".join(section for section in sections(text) if section_path(section) in scope)


def main(arguments):
    """Write the diff at `arguments[0]` restricted to the mutation scope to `arguments[1]`."""
    if len(arguments) not in (2, 3):
        print(__doc__.strip().splitlines()[-2], file=sys.stderr)
        return 2
    diff_path, output_path = pathlib.Path(arguments[0]), pathlib.Path(arguments[1])
    root = pathlib.Path(arguments[2] if len(arguments) == 3 else ".")
    scope = frozenset(security_scope.security_scope(root))
    restricted = restrict(diff_path.read_text(encoding="utf-8"), scope)
    output_path.write_text(restricted, encoding="utf-8")
    kept = sum(1 for section in sections(restricted) if section_path(section) is not None)
    print(f"{kept} changed file(s) in the mutation scope (T15).")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

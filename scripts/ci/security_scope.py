"""The security scope of spec/05-engineering-standards.md T14, which is also the mutation scope of
T15.

The scope is every Rust file of the `security` crate, every file of `e4-plan` whose first doc
comment (S2) cites a rule of E4-6, and every file of `e2-bind` whose first doc comment cites a
rule of E2-4. The first doc comment of a file is its first run of consecutive `//!` lines; a file
that starts with anything else has none. A rule of E4-6 is cited as `E4-6` followed by a dot (a
rule such as `E4-6.3`) or by a character that cannot continue a rule ID.

Usage: python3 scripts/ci/security_scope.py [repository-root]
Prints the files of the scope, one per line, relative to the root, sorted.
"""
import pathlib
import re
import sys

# The crate whose every file is in scope, and the crates whose files are in scope when their first
# doc comment cites a rule of the given section (T14).
WHOLE_CRATE = "crates/security/src"
CITING_CRATES = (
    ("crates/e4-plan/src", "E4-6"),
    ("crates/e2-bind/src", "E2-4"),
)
DOC_COMMENT = "//!"


def first_doc_comment(text):
    """The text of the first run of `//!` lines at the start of a file, ignoring blank lines
    before it, or the empty string when the file starts with anything else."""
    lines = []
    for line in text.splitlines():
        stripped = line.strip()
        if stripped.startswith(DOC_COMMENT):
            lines.append(stripped[len(DOC_COMMENT):])
        elif lines or stripped:
            break
    return "\n".join(lines)


def cites_section(comment, section):
    """Whether `comment` cites a rule of `section` (`E4-6`): the section itself or one of its rules,
    never another section that only starts with the same characters (`E4-60`)."""
    pattern = re.compile(rf"(?<![\w-]){re.escape(section)}(?![\w-])")
    return pattern.search(comment) is not None


def rust_files(directory):
    """Every `.rs` file under `directory`, sorted."""
    return sorted(directory.rglob("*.rs"))


def security_scope(root):
    """The files of the security scope, relative to `root`, as sorted POSIX paths."""
    root = pathlib.Path(root)
    files = list(rust_files(root / WHOLE_CRATE))
    for directory, section in CITING_CRATES:
        for path in rust_files(root / directory):
            if cites_section(first_doc_comment(path.read_text(encoding="utf-8")), section):
                files.append(path)
    return sorted(path.relative_to(root).as_posix() for path in files)


def main(arguments):
    """Print the security scope of the repository at the optional root."""
    root = pathlib.Path(arguments[0] if arguments else ".")
    for path in security_scope(root):
        print(path)
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

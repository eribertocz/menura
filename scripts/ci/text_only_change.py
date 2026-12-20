"""Decide whether a pull request is a text-only change (CI-6.2).

A pull request is a text-only change when every file it changes is a Markdown file (`*.md`),
`spec/coverage-exempt.txt`, `spec/coverage-scope.txt` or `spec/required-checks.txt`. On a
text-only change the jobs that build or test the code skip their work; every check still reports
under its own name. Any event other than a pull request, a push to main included, is never a
text-only change, so it runs every job (CI-4.5). A pull request that changes no file is not a
text-only change either.

The decision is written as the step output `text_only` (`true` or `false`) to the file named by
GITHUB_OUTPUT, and printed.

Usage: python3 scripts/ci/text_only_change.py EVENT_NAME [BASE_SHA HEAD_SHA]
BASE_SHA and HEAD_SHA are required when EVENT_NAME is `pull_request`.
Exit status: 0 when the decision is made, 1 on a usage error or a failed `git diff`.
"""
import os
import subprocess
import sys

TEXT_SUFFIX = ".md"
TEXT_FILES = frozenset({
    "spec/coverage-exempt.txt",
    "spec/coverage-scope.txt",
    "spec/required-checks.txt",
})
PULL_REQUEST_EVENT = "pull_request"


def is_text_file(path):
    """Return True when no job that builds or tests the code reads the repository-relative path."""
    return path.endswith(TEXT_SUFFIX) or path in TEXT_FILES


def is_text_only(changed_paths):
    """Return True when at least one path changed and every changed path is a text file."""
    return bool(changed_paths) and all(is_text_file(path) for path in changed_paths)


def decide(event_name, read_changed_paths):
    """Return True when the event is a pull request whose changed paths are all text files.

    `read_changed_paths` is called only for a pull request, so a push never reads the changes.
    """
    if event_name != PULL_REQUEST_EVENT:
        return False
    return is_text_only(read_changed_paths())


def changed_paths_between(base, head):
    """Return every path added, modified, deleted or renamed (both sides) since the merge base."""
    output = subprocess.run(
        ["git", "diff", "--name-only", "--no-renames", f"{base}...{head}"],
        check=True,
        capture_output=True,
        text=True,
    ).stdout
    return [line for line in output.splitlines() if line]


def output_line(text_only):
    """Return the GITHUB_OUTPUT line that carries the decision."""
    return f"text_only={'true' if text_only else 'false'}\n"


def main(arguments):
    """Make the decision for the event of the arguments and write it as the step output."""
    if not arguments or (arguments[0] == PULL_REQUEST_EVENT and len(arguments) != 3):
        print(__doc__, file=sys.stderr)
        return 1
    event_name = arguments[0]
    try:
        text_only = decide(event_name, lambda: changed_paths_between(arguments[1], arguments[2]))
    except subprocess.CalledProcessError as error:
        print(f"::error title=text-only change (CI-6.2)::git diff failed: {error.stderr.strip()}")
        return 1
    line = output_line(text_only)
    output_path = os.environ.get("GITHUB_OUTPUT")
    if output_path:
        with open(output_path, "a", encoding="utf-8") as output:
            output.write(line)
    print(line, end="")
    if text_only:
        print("Text-only change: the jobs that build or test the code skip their work (CI-6.2).")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))

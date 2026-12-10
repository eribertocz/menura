"""Dependency watch (spec/09-continuous-integration.md CI-2 `dependency-watch`).

Reads the JSON report of a failed `cargo deny --locked --format json check` on `main` and reports
it in one issue labeled `impl`, titled "Dependency check fails on main", with the failing advisory
IDs, the yanked crates and the link to the run. While such an issue is open, it adds a comment to
it instead of opening another. It never changes code or `Cargo.lock`.

The report holds one JSON object per line, as cargo-deny writes them on standard error; lines that
are not JSON objects are ignored. Only diagnostics of severity `error` fail the check, so only
those are listed.

Reads the repository from GITHUB_REPOSITORY, a token that can write issues from GITHUB_TOKEN, and
the run from GITHUB_SERVER_URL and GITHUB_RUN_ID.

Usage: python3 scripts/ci/dependency_watch.py <cargo-deny-report>
Exit status: 0 when the failure was reported, 1 when it could not be.
"""
import json
import os
import pathlib
import sys
import urllib.request

TITLE = "Dependency check fails on main"
LABEL = "impl"
API = "https://api.github.com"
PAGE_SIZE = 100


def read_diagnostics(text):
    """The `fields` of every diagnostic of severity `error` in a cargo-deny JSON report."""
    diagnostics = []
    for line in text.splitlines():
        try:
            entry = json.loads(line)
        except json.JSONDecodeError:
            continue
        if not isinstance(entry, dict) or entry.get("type") != "diagnostic":
            continue
        fields = entry.get("fields", {})
        if fields.get("severity") == "error":
            diagnostics.append(fields)
    return diagnostics


def advisory_ids(diagnostics):
    """The sorted, distinct IDs of the advisories that fail the check."""
    ids = set()
    for fields in diagnostics:
        advisory = fields.get("advisory")
        if isinstance(advisory, dict) and advisory.get("id"):
            ids.add(advisory["id"])
    return sorted(ids)


def yanked_crates(diagnostics):
    """The sorted, distinct `name version` of the yanked crates that fail the check."""
    crates = set()
    for fields in diagnostics:
        if fields.get("code") != "yanked":
            continue
        for label in fields.get("labels", []):
            name_and_version = label.get("span", "").split()[:2]
            if len(name_and_version) == 2:
                crates.add(" ".join(name_and_version))
    return sorted(crates)


def bullet_list(items):
    """A Markdown list of code spans, or `none` when there is no item."""
    if not items:
        return "none\n"
    return "".join(f"- `{item}`\n" for item in items)


def report(diagnostics, run_url):
    """The Markdown body of the issue or comment for one failed check."""
    return (
        "`cargo deny --locked check` fails on `main`.\n\n"
        f"Failing advisories:\n{bullet_list(advisory_ids(diagnostics))}\n"
        f"Yanked crates:\n{bullet_list(yanked_crates(diagnostics))}\n"
        f"Run: {run_url}\n"
    )


def open_issue_number(issues):
    """The number of the open issue titled TITLE, or None; pull requests are not issues."""
    for issue in issues:
        if issue.get("title") == TITLE and "pull_request" not in issue:
            return issue["number"]
    return None


def github(method, path, token, payload=None):
    """One GitHub REST API call; returns the decoded JSON response."""
    data = None if payload is None else json.dumps(payload).encode("utf-8")
    request = urllib.request.Request(
        f"{API}{path}",
        data=data,
        method=method,
        headers={
            "Accept": "application/vnd.github+json",
            "Authorization": f"Bearer {token}",
            "X-GitHub-Api-Version": "2022-11-28",
        },
    )
    with urllib.request.urlopen(request, timeout=30) as response:
        return json.load(response)


def open_issues(repository, token):
    """Every open issue and pull request labeled LABEL, page by page."""
    issues = []
    page = 1
    while True:
        batch = github(
            "GET",
            f"/repos/{repository}/issues?labels={LABEL}&state=open&per_page={PAGE_SIZE}&page={page}",
            token,
        )
        issues.extend(batch)
        if len(batch) < PAGE_SIZE:
            return issues
        page += 1


def main(arguments, environment):
    if len(arguments) != 1:
        print("usage: dependency_watch.py <cargo-deny-report>", file=sys.stderr)
        return 1
    repository = environment.get("GITHUB_REPOSITORY")
    token = environment.get("GITHUB_TOKEN")
    run_id = environment.get("GITHUB_RUN_ID")
    if not repository or not token or not run_id:
        print("GITHUB_REPOSITORY, GITHUB_TOKEN and GITHUB_RUN_ID are required", file=sys.stderr)
        return 1
    server = environment.get("GITHUB_SERVER_URL", "https://github.com")
    run_url = f"{server}/{repository}/actions/runs/{run_id}"
    diagnostics = read_diagnostics(pathlib.Path(arguments[0]).read_text(encoding="utf-8"))
    body = report(diagnostics, run_url)
    number = open_issue_number(open_issues(repository, token))
    if number is None:
        issue = github("POST", f"/repos/{repository}/issues", token, {"title": TITLE, "body": body, "labels": [LABEL]})
        print(f"opened #{issue['number']}: {issue['html_url']}")
    else:
        comment = github("POST", f"/repos/{repository}/issues/{number}/comments", token, {"body": body})
        print(f"commented on #{number}: {comment['html_url']}")
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:], os.environ))

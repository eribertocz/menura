"""Mutation watch (spec/09-continuous-integration.md CI-7.5 `mutants-full`).

Reports a mutation score below the floor on `main` in one issue labeled `impl`, titled "Mutation
score below the floor on main", whose body `check_mutants.py full` wrote: the score, the floor and
the missed mutants. While such an issue is open, it adds a comment to it instead of opening
another. It never changes code or floors.

Reads the repository from GITHUB_REPOSITORY and a token that can write issues from GITHUB_TOKEN.

Usage: python3 scripts/ci/mutants_watch.py <report.md>
Exit status: 0 when the report was posted, 1 when it could not be.
"""
import json
import os
import pathlib
import sys
import urllib.request

TITLE = "Mutation score below the floor on main"
LABEL = "impl"
API = "https://api.github.com"
PAGE_SIZE = 100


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


def open_issues(repository, token, call=github):
    """Every open issue and pull request labeled LABEL, page by page."""
    issues = []
    page = 1
    while True:
        batch = call(
            "GET",
            f"/repos/{repository}/issues?labels={LABEL}&state=open&per_page={PAGE_SIZE}&page={page}",
            token,
        )
        issues.extend(batch)
        if len(batch) < PAGE_SIZE:
            return issues
        page += 1


def post(repository, token, body, call=github):
    """Open the issue, or comment on the open one; returns a line that says which."""
    number = open_issue_number(open_issues(repository, token, call))
    if number is None:
        issue = call("POST", f"/repos/{repository}/issues", token, {"title": TITLE, "body": body, "labels": [LABEL]})
        return f"opened #{issue['number']}: {issue['html_url']}"
    comment = call("POST", f"/repos/{repository}/issues/{number}/comments", token, {"body": body})
    return f"commented on #{number}: {comment['html_url']}"


def main(arguments, environment):
    """Post the report of the first argument."""
    if len(arguments) != 1:
        print("usage: mutants_watch.py <report.md>", file=sys.stderr)
        return 1
    repository = environment.get("GITHUB_REPOSITORY")
    token = environment.get("GITHUB_TOKEN")
    if not repository or not token:
        print("GITHUB_REPOSITORY and GITHUB_TOKEN are required", file=sys.stderr)
        return 1
    body = pathlib.Path(arguments[0]).read_text(encoding="utf-8")
    print(post(repository, token, body))
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:], os.environ))

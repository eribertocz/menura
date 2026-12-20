"""Ruleset watch (spec/09-continuous-integration.md CI-2 `ruleset-watch`, rule CI-3.3).

Compares the required status checks of the live ruleset of `main` with
`spec/required-checks.txt`. On a difference it reports the missing checks (in the file, not in
the ruleset) and the extra checks (in the ruleset, not in the file) in one issue labeled `impl`,
titled "Required checks differ from the specification", with the link to the run. While such an
issue is open, it adds a comment to it instead of opening another. It never changes the ruleset:
it only reads the rules that apply to `main`.

The live checks are the `required_status_checks` rules of every active ruleset that applies to
`main`, as `GET /repos/{owner}/{repo}/rules/branches/main` returns them.

Reads the repository from GITHUB_REPOSITORY, a token that can read the repository and write
issues from GITHUB_TOKEN, and the run from GITHUB_SERVER_URL and GITHUB_RUN_ID.

Usage: python3 scripts/ci/ruleset_watch.py <required-checks-file>
Exit status: 0 when the checks are equal, 1 when they differ (after reporting) or on an error; a
failed GitHub API request prints one `::error` line.
"""
import json
import os
import pathlib
import sys
import urllib.error
import urllib.request

TITLE = "Required checks differ from the specification"
LABEL = "impl"
BRANCH = "main"
STATUS_CHECKS_RULE = "required_status_checks"
API = "https://api.github.com"
PAGE_SIZE = 100


def required_checks(text):
    """The check names of `spec/required-checks.txt`, in file order; `#` lines and blanks are
    ignored."""
    return [line.strip() for line in text.splitlines() if line.strip() and not line.lstrip().startswith("#")]


def live_checks(rules):
    """The contexts of every `required_status_checks` rule of a branch rules response."""
    checks = set()
    for rule in rules:
        if rule.get("type") != STATUS_CHECKS_RULE:
            continue
        for check in rule.get("parameters", {}).get("required_status_checks", []):
            checks.add(check["context"])
    return checks


def compare(expected, live):
    """The sorted missing checks (expected, not live) and extra checks (live, not expected)."""
    return sorted(set(expected) - set(live)), sorted(set(live) - set(expected))


def bullet_list(items):
    """A Markdown list of code spans, or `none` when there is no item."""
    if not items:
        return "none\n"
    return "".join(f"- `{item}`\n" for item in items)


def report(missing, extra, run_url):
    """The Markdown body of the issue or comment for one difference."""
    return (
        f"The required status checks of the ruleset of `{BRANCH}` differ from "
        "`spec/required-checks.txt` (CI-3.3).\n\n"
        f"Missing from the ruleset:\n{bullet_list(missing)}\n"
        f"Extra in the ruleset:\n{bullet_list(extra)}\n"
        f"Run: {run_url}\n"
    )


def open_issue_number(issues):
    """The number of the open issue titled TITLE, or None; pull requests are not issues."""
    for issue in issues:
        if issue.get("title") == TITLE and "pull_request" not in issue:
            return issue["number"]
    return None


def all_pages(api, path):
    """Every item of a paginated GET of `path`, page by page."""
    separator = "&" if "?" in path else "?"
    items = []
    page = 1
    while True:
        batch = api("GET", f"{path}{separator}per_page={PAGE_SIZE}&page={page}")
        items.extend(batch)
        if len(batch) < PAGE_SIZE:
            return items
        page += 1


def run(repository, required_text, run_url, api):
    """Compare the live checks with the file and report a difference; returns the exit status.

    `api(method, path, payload=None)` makes one GitHub REST call and returns its decoded JSON.
    """
    rules = all_pages(api, f"/repos/{repository}/rules/branches/{BRANCH}")
    missing, extra = compare(required_checks(required_text), live_checks(rules))
    if not missing and not extra:
        print(f"The required checks of `{BRANCH}` equal spec/required-checks.txt (CI-3.3).")
        return 0
    body = report(missing, extra, run_url)
    print(body)
    number = open_issue_number(all_pages(api, f"/repos/{repository}/issues?labels={LABEL}&state=open"))
    if number is None:
        issue = api("POST", f"/repos/{repository}/issues", {"title": TITLE, "body": body, "labels": [LABEL]})
        print(f"opened #{issue['number']}: {issue['html_url']}")
    else:
        comment = api("POST", f"/repos/{repository}/issues/{number}/comments", {"body": body})
        print(f"commented on #{number}: {comment['html_url']}")
    return 1


def github_api(token):
    """A function that makes one GitHub REST API call with `token` and returns its JSON."""
    def call(method, path, payload=None):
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
    return call


def main(arguments, environment):
    """Run the watch for the repository and run of `environment` on the file of `arguments`."""
    if len(arguments) != 1:
        print("usage: ruleset_watch.py <required-checks-file>", file=sys.stderr)
        return 1
    repository = environment.get("GITHUB_REPOSITORY")
    token = environment.get("GITHUB_TOKEN")
    run_id = environment.get("GITHUB_RUN_ID")
    if not repository or not token or not run_id:
        print("GITHUB_REPOSITORY, GITHUB_TOKEN and GITHUB_RUN_ID are required", file=sys.stderr)
        return 1
    server = environment.get("GITHUB_SERVER_URL", "https://github.com")
    run_url = f"{server}/{repository}/actions/runs/{run_id}"
    required_text = pathlib.Path(arguments[0]).read_text(encoding="utf-8")
    try:
        return run(repository, required_text, run_url, github_api(token))
    except urllib.error.URLError as error:
        print(f"::error title=ruleset-watch::GitHub API request failed: {error}")
        return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:], os.environ))

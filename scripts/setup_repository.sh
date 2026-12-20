#!/usr/bin/env bash
# Configure the GitHub repository as spec/06-development-workflow.md requires.
# Run by the maintainer with an authenticated GitHub CLI (gh auth login), from any directory.
# Claude sessions cannot run it: their GitHub access does not allow repository settings.
# Running it again updates each ruleset in place, so it also applies a changed
# spec/required-checks.txt (CI-3.3).
# Usage: scripts/setup_repository.sh OWNER/REPO
set -euo pipefail

repository="${1:?usage: scripts/setup_repository.sh OWNER/REPO}"
required_checks="$(dirname "$0")/../spec/required-checks.txt"
# The repository role id of the admin role, the maintainer's role, for a ruleset bypass.
admin_role_id=5

# Create the ruleset whose JSON is $1, or replace the ruleset of the same name.
apply_ruleset() {
  local body="$1" name identifier
  name="$(printf '%s' "$body" | python3 -I -c 'import json, sys; print(json.load(sys.stdin)["name"])')"
  identifier="$(gh api "repos/$repository/rulesets?per_page=100" --jq ".[] | select(.name == \"$name\") | .id")"
  if [ -n "$identifier" ]; then
    printf '%s' "$body" | gh api --method PUT "repos/$repository/rulesets/$identifier" --input - > /dev/null
  else
    printf '%s' "$body" | gh api --method POST "repos/$repository/rulesets" --input - > /dev/null
  fi
}

# The `required_status_checks` rule of spec/required-checks.txt: one check per line, without the
# `#` lines and blanks.
required_checks_rule() {
  python3 -I - "$required_checks" <<'PYTHON'
import json
import sys

with open(sys.argv[1], encoding="utf-8") as file:
    checks = [line.strip() for line in file if line.strip() and not line.lstrip().startswith("#")]
print(json.dumps({"type": "required_status_checks", "parameters": {
    "strict_required_status_checks_policy": False,
    "do_not_enforce_on_create": False,
    "required_status_checks": [{"context": check} for check in checks],
}}))
PYTHON
}

echo "Labels"
gh label create spec        --repo "$repository" --color 1D76DB --description "Taken by the specification session" --force
gh label create impl        --repo "$repository" --color 0E8A16 --description "Taken by the implementation session" --force
gh label create spec-defect --repo "$repository" --color D93F0B --description "The specification is ambiguous or incomplete" --force
gh label create ossie-watch --repo "$repository" --color 5319E7 --description "Apache Ossie release or change" --force
gh label create study       --repo "$repository" --color C5DEF5 --description "Development-line study work" --force

echo "Ruleset: protect main, with the required checks of spec/required-checks.txt (WF-6.1, CI-3.3)"
apply_ruleset "$(cat <<JSON
{
  "name": "protect-main",
  "target": "branch",
  "enforcement": "active",
  "conditions": {"ref_name": {"include": ["~DEFAULT_BRANCH"], "exclude": []}},
  "rules": [
    {"type": "deletion"},
    {"type": "non_fast_forward"},
    {"type": "required_linear_history"},
    {"type": "pull_request", "parameters": {
      "required_approving_review_count": 0,
      "dismiss_stale_reviews_on_push": true,
      "require_code_owner_review": false,
      "require_last_push_approval": false,
      "required_review_thread_resolution": true
    }},
    $(required_checks_rule)
  ]
}
JSON
)"

echo "Ruleset: protect tags (WF-6.1)"
apply_ruleset "$(cat <<'JSON'
{
  "name": "protect-tags",
  "target": "tag",
  "enforcement": "active",
  "conditions": {"ref_name": {"include": ["~ALL"], "exclude": []}},
  "rules": [{"type": "deletion"}, {"type": "non_fast_forward"}, {"type": "update"}]
}
JSON
)"

# A separate ruleset, so that the maintainer's bypass covers the creation of tags only and every
# rule of protect-tags still holds for the maintainer.
echo "Ruleset: only the maintainer creates tags (CI-3.3)"
apply_ruleset "$(cat <<JSON
{
  "name": "restrict-tag-creation",
  "target": "tag",
  "enforcement": "active",
  "conditions": {"ref_name": {"include": ["~ALL"], "exclude": []}},
  "bypass_actors": [{"actor_id": $admin_role_id, "actor_type": "RepositoryRole", "bypass_mode": "always"}],
  "rules": [{"type": "creation"}]
}
JSON
)"

echo "Done."

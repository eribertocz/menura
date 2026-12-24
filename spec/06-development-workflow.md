# 6. Development workflow

## 6.1 Roles

| Role | Who | Responsibilities |
|---|---|---|
| Maintainer | Project owner (a human) | Approves the specification, reviews and merges pull requests, creates release tags. The final authority. |
| Specification author | Claude, specification session | Writes and corrects the specification. Turns each specification task into an issue. Never writes implementation code. |
| Implementer | Claude Code, implementation session | Implements one issue at a time: branch, commits, push, pull request. Never merges, never tags, never edits the specification. |
| Ossie watcher | Scheduled CI job | Opens an issue when Apache Ossie publishes a release or changes its specification. |

## 6.2 Who does what

| Action | Maintainer | Specification author | Implementer | Watcher |
|---|---|---|---|---|
| Edit specification | Approves | Yes, by pull request | No; reports defects as issues | No |
| Create issues | Yes | Yes, from specification tasks | Only to report a specification defect or a bug it found | Yes, Apache Ossie changes |
| Create branch, commit, push | — | Specification branches only | Yes, one branch per issue | No |
| Open pull request | — | Specification pull requests | Yes | No |
| Review pull request | Yes, required | — | Responds to review | — |
| Merge to `main` | **Only the maintainer** (by hand, in GitHub) | No (denied by WF-6.2) | No (denied by WF-6.2) | No |
| Create tag and release | **Only the maintainer** | No (denied) | No (denied) | No |

## 6.3 Repository rules

- `main` is protected by a ruleset: no direct pushes, pull request required, blocking CI checks required (WF-6.1).
- Tags are protected: only the maintainer can create them.
- Branch names: `issue-<number>-<short-name>` (implementation) and `spec/<topic>` (specification), WF-6.3.
- Commits follow Conventional Commits (`feat:`, `fix:`, `test:`, `docs:`, `refactor:`), with the issue number in the message.
- One issue produces one pull request. A pull request touches only what its issue asks for.

## 6.4 Issue format

Every implementation issue contains:

1. The stage and the specification section it implements.
2. The rule IDs it covers.
3. **Read:** the exact files and sections to read, and nothing else.
4. Executable acceptance criteria: the conformance cases that must pass.
5. What is explicitly out of scope.
6. **Depends on** and **Parallel with**: the issues it needs merged first, and those it can run alongside.
7. **Files:** every file the pull request may change. An issue that adds a workspace crate also lists its registration: the crate's entry in `deny.toml` `[bans].allow`, its layer in `scripts/ci/check_dependency_graph.py` and in `crates/cli/tests/dependency_graph.rs`, and its member line in `Cargo.toml`.

**Issue sizing.** A common rule of the platform (adopted on the request issue #850).

- **WF-4.1** **One area per issue.** The specification session cuts implementation issues by type of work, one area per issue (for example: contract checks, code hygiene, one stage, one dialect), neither tiny nor huge. Each issue is one session, one pull request and one CI run, and the implementer keeps the context of one kind of work. Small issues of one area are grouped into one. An area is split only when it would not fit in one review.
- **WF-4.2** **Files checked first.** Before opening an issue, the specification session checks every file the work will touch and lists each one under **Files** (item 7), so the implementation session is never blocked by a missing file.

## 6.5 Pull request checklist

A pull request can be merged only if:

- every rule ID in its issue has passing tests,
- CI is green, including the boundary rules (A1–A6) and the engineering standards (chapter 5),
- it changes no file outside its issue's scope,
- every deviation from the specification has been raised as an issue and is not hidden in code.

## 6.6 Two sessions, one GitHub identity

The specification session and the implementation session are two separate Claude sessions with
different instructions. Both act on GitHub through the **maintainer's account**; GitHub cannot
tell them apart. The separation is therefore enforced by mechanisms that do not depend on the
agent's goodwill:

| ID | Mechanism | Enforced by |
|---|---|---|
| WF-6.1 | **No direct writes to `main`.** A ruleset on `main` requires a pull request and the blocking CI checks, and forbids force pushes and deletion. Only squash merging is enabled, so each pull request lands as one commit whose subject ends with its number, which the changelog script reads. Tags are protected by a second ruleset. | GitHub |
| WF-6.2 | **Only the maintainer merges, tags and changes settings.** The committed `.claude/settings.json` denies, at tool level, the commands that merge, approve, tag, release, push to `main`, call the raw GitHub API or change repository settings. Deny rules apply as soon as a session starts. | Claude Code |
| WF-6.3 | **Scope by branch.** Specification sessions push only branches named `spec/<topic>`; implementation sessions only `issue-<number>-<topic>`. The `scope` CI check fails a `spec/` branch that changes files outside the specification scope, an `issue-` branch that changes files inside it, and any other branch name. | GitHub Actions |
| WF-6.4 | **History shows the AI.** Every commit carries a `Co-Authored-By` trailer naming the AI. | Commit convention, checked by CI |
| WF-6.5 | **One session per issue.** Each issue carries exactly one of the labels `spec` or `impl`; other labels (`spec-defect`, `ossie-watch`, `study`) describe it and never assign it. | `issue-label` CI check |

The **specification scope** is `spec/`, `AGENTS.md`, `CLAUDE.md`, `.claude/`, `.github/ISSUE_TEMPLATE/`,
`.github/PULL_REQUEST_TEMPLATE.md`, `scripts/build_index.py` and `scripts/check_examples.py`.

- **WF-6.3a** **Contract files land with their code.** When a new member of a contract must reach `main` together with the code that reads it (the contract types reject unknown fields, CON-1), the specification pull request merges the rule in prose only, and the implementation pull request carries the schema, its example and the corpus documents. Before that session starts, the maintainer lists those exact paths for its branch in `.github/contract-paths.txt` (owned by the maintainer, CODEOWNERS), one line `<branch> <path>`; the `scope` check, reading that file from the base commit, allows on that `issue-` branch exactly those paths inside the specification scope and nothing else. The specification session names the paths in the issue under **Files** and reviews them in the pull request (section 6.7).
- **WF-6.6** Sessions MUST run as single-repository cloud sessions started in this repository, because only those read the committed `.claude/settings.json` (its deny rules apply from the first command, without a trust step).
- **WF-6.6a** Limits, stated plainly. GitHub enforces WF-6.1 for every actor, so nothing reaches `main` without a pull request and green checks. Merging, however, is done with the maintainer's own account, which the sessions share; GitHub cannot tell who pressed merge. The deny rules stop a session from running the merge, approve, tag and settings commands directly, but they are a tool guard, not a sandbox: a session that wrote its own program to call the API could evade them. That is why AGENTS.md forbids working around a denied command, why the review session checks every pull request, and why the maintainer reviews the repository's merge history (every merge must be one the maintainer made). GitHub GraphQL is not available in cloud sessions, so sessions use the REST API through `gh api`; the deny rules block its merge, approval, release, tag, ref and settings paths and the `PUT` and `DELETE` methods. Editing the title or body of an issue or pull request (`PATCH`) is allowed. The same guard covers GitHub MCP tools: every MCP tool whose name contains `merge`, `review`, `release`, `ruleset`, `protection`, `delete`, `create_tag`, `create_ref`, `update_ref`, `secret`, `settings`, `collaborator` or `webhook` is denied. A session that meets a denied action stops and asks the maintainer; it never reaches the same result through another tool (AGENTS.md section 1).
- **WF-6.7** Approval is the maintainer's merge itself: GitHub does not let an account approve its own pull request, so no approval count is required. The maintainer reviews the pull request, and the specification session's review comment (section 6.7), before merging.
- **WF-6.8** **Decisions stay current.** A specification pull request that changes a rule so that it no longer matches a decision record in `spec/decisions/` adds, in the same pull request, a decision record that supersedes the old one, in whole or naming its items, and adds a line to the old record pointing to the new one.
- **WF-6.9** **One session per job.** Each implementation job of medium or large size (one issue, one branch, one pull request) runs in its own cloud session. A session does one job and is archived when its pull request merges or closes; the next job starts in a new session, never in a long-lived one. The first message of the session carries everything it needs: the issue, the files to read, the files it may change and the acceptance criteria. Only sessions whose files do not overlap run at the same time.
- **WF-6.10** **Subagents only read.** A session starts a subagent only for a short read-only task: a search across many files that returns its conclusion alone, or an independent second review (security, errors) that receives the code and the rules, never the opinion of the session that asks for it. A subagent writes no code, pushes nothing, posts nothing on GitHub and starts no other subagent; at most two run at once. A session does the task itself when a few queries suffice, and checks in the code every important claim of a subagent before relying on it. WF-6.9 and WF-6.10 grant no permission and change no check, test, review or approval.

## 6.7 Pull request review

Every implementation pull request is reviewed twice:

1. **Specification review** by the specification session. It checks traceability (every rule ID
   tested), scope (only the issue's files), engineering standards and any deviation from the
   specification, and posts its findings as a review comment. It never approves and never merges.
2. **Maintainer review**, which is the approval that branch protection requires, followed by the merge.

## 6.8 Who owns the CI rules

- **WF-8.0** CI runs on **GitHub Actions**, automatically: on every push to a pull request branch, on every merge to `main`, and on a daily schedule (Apache Ossie watch, OSS-4.1). Branch protection makes the blocking checks required, so a pull request cannot be merged until they pass.


| Layer | Defined by | Implemented by | Changed by |
|---|---|---|---|
| What CI must check (rules A1–A6, S, Q, T) | This specification | — | Specification pull request, approved by the maintainer |
| Workflow files (`.github/workflows/`, `deny.toml`, lint configuration) | This specification | Implementer, in the 0.1.0 issues | Implementation pull request, approved by the maintainer |
| Repository settings (branch protection, tag protection, required checks, labels) | This specification | Maintainer, running `scripts/setup_repository.sh`, which the specification session provides before implementation starts | Maintainer only |

- `CODEOWNERS` assigns `.github/`, `deny.toml`, lint configuration and `CODEOWNERS` itself to the maintainer.
- An implementation pull request MUST NOT weaken a check (disable a lint, skip a test, widen an allowlist). If a check blocks legitimate work, the implementer opens a specification issue.

## 6.9 Language

- **WF-9.1** English is the only language of the repository: code, identifiers, comments, documentation, commit messages, branch names, issues, pull requests, review comments and error messages.
- **WF-9.2** The rule applies to every session and every account, whatever language the maintainer uses in conversation.
- **WF-9.3** The issue and pull request templates are written in English. A CI check flags pull request titles, bodies and commit subjects containing characters outside ASCII letters, digits and punctuation, or common non-English stop words; it warns and does not block. The `review-pr` skill checks the language.

## 6.10 Version hand-over

A common rule of the platform (`ornis` FLU-14, request issue #850). The hand-over lives only in
`.claude/handoff.md` and the recipe only in `.claude/lessons.md`; no other file repeats them.

- **WF-11.1** **Next version ready.** When a version is released, the specification session leaves the next version specified before it leaves: its rules written and its issues created by area and type of work, medium or large, never small, each with every file checked (WF-4.1, WF-4.2).
- **WF-11.2** **Hand-over.** It rewrites `.claude/handoff.md` whole, in at most one page: what was released, with its tag and date; the next version, with its dates of implementation, freeze and tag, and its issues in order; the neighbors read that day (WF-10.2) and the link of the dependency board (WF-10.7); open items; requests to other modules and their answers; the maintainer's decisions since the last hand-over; decisions pending; points to verify.
- **WF-11.3** **Recipe.** It adds to `.claude/lessons.md`, which grows and is never rewritten whole, one rule per line: what made the work faster, every mistake with how to avoid it, how to work with implementation sessions and with the maintainer, the economy of tokens, and what is particular to this repository.
- **WF-11.4** **Close everything.** No session left working, no pull request open without a written reason, no old scheduled task.
- **WF-11.5** **Next author.** The next specification session reads `AGENTS.md`, `.claude/handoff.md` and `.claude/lessons.md`, reviews the version already specified, fixes its gaps and starts. It never redoes what is done.

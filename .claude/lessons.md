# Lessons of the specification session

The recipe (WF-11.3). Each line is one rule. Add to it at every hand-over; never rewrite it whole.

## Speed

- Group work by area: one medium or large issue per area, every file listed (WF-4.1, WF-4.2).
- Text-only pull requests skip the build jobs (CI-6.2) and finish in about two minutes.
- Push once per round (CI-6.5); merge `main` into a branch only right before it is next to merge.
- Prepare the next implementation issue while the current pull request waits for CI.
- Specify a version before it starts, so implementation sessions never wait for answers.
- After each merge, tell the next pull request's session to merge `main` at once, so its CI runs while the maintainer reviews.
- Duplicate `cancelled` check runs on a head are superseded runs; look for a `success` run of the same name before acting.

## Mistakes and how to avoid them

- A merge commit made with `git merge --no-edit` lacks the `Co-Authored-By` trailer and fails
  WF-6.4; history cannot be rewritten. Always merge with `-m` and both trailers.
- An issue without exactly one of `spec` or `impl` fails `issue-label`; label every issue,
  including `spec-defect` ones, when it is created.
- Bumping a schema `$id` needs the example at the same version (CON-3). A new member cannot
  appear in the example or the valid corpus before the Rust type has it (`deny_unknown_fields`).
- A schema change at an unchanged version fails the contract check; settle details in prose
  when the schema does not need to change.
- Remove conflict markers after every merge, and run all local checks before pushing.
- Name the source of a rule correctly (platform rules come from `ornis`).
- A pull request with a merge conflict gets no `pull_request` CI at all; test with `git merge-tree --write-tree origin/main origin/<branch>` when CI does not start.
- `gh api` calls whose text contains "merge" (for example `.merged`, `mergeable`) are denied; read `.draft`, `.head.sha` and `compare/main...<sha>` `.behind_by` instead.
- Give the CI watcher the full SHA; a short SHA matches nothing.
- Downloads with `curl` or `wget` are denied even with the maintainer's consent; ask the publishing module for a checksum on its request issue.
- A release needs its own preparation pull request (`docs/release-checklist.md` steps 1 to 7: version, changelog, baseline, README status); plan it before the tag date.
- Before tagging, the version row must list exactly what shipped (7.2a rule 11); move unfinished issues with the maintainer's approval before the tag, not after.
- Before the first release of a new workflow, run its jobs on a branch end to end, delivery check included; a release workflow that never ran fails on the tag, and a published release cannot be changed.
- Ask the neighbor that checks a release (`ornis` CMP-6) to record the signing identity before the first tag.
- Never widen an issue's scope by a message to a session; edit the issue with the maintainer's written approval first.

## Working with implementation sessions

- Give one issue, its branch name, and the rule "stop and ask on observable doubts".
- Answer their questions within the hour; a blocked session is the slowest path.
- Leave internal choices to them; decide observable behavior in a spec pull request.

## Working with the maintainer

- Speak the maintainer's language in chat; the repository stays in English.
- Give one merge link at a time, with its full SHA, only when it is green, current and conflict-free.
- End every message with the pending merge link or the next one.
- Never change a plan, scope or release order without explicit approval.
- When a command is denied, stop and ask; never reach the same result another way.

## Economy of tokens

- Write short messages; read only the sections needed; use `--jq` to cut API output.
- Use background watchers for CI instead of polling in the conversation.
- A contract's schema, example and corpus for a new member land with the implementation that reads them: the Rust contract types reject unknown fields, so a specification-only pull request keeps only the prose.
- Give an implementation session its whole scope in the first message; a later message may arrive after it pushes (#1031 first missed the Ossie commit).
- After each merge, merge `main` into every open pull request and test each pair with `git merge-tree` before giving links.
- Never let a subagent write or push; an implementation job gets its own session (WF-6.9, WF-6.10).
- Give the tag link only after every check on the tag commit has passed, macOS included, prefilled with tag, target and title, together with the release notes of 7.1 rule 10 (added, changed, fixed, deprecated, contract versions produced and accepted).
- Read Apache Ossie through the public git proxy (`git clone https://github.com/apache/ossie`); its GitHub API is not available here.
- Only squash merging is enabled; the changelog script reads the squash subjects.
- Before every tag, check the last run of every scheduled workflow (generated-inputs, mutants-full, dependency-watch, ruleset-watch, ossie-watch), open watch issues and the compatibility capture of the previous version (7.2a rule 12). 1.6.0 and 1.7.0 needed patches because only pull request CI was checked; 1.8.0 found two defects, a stale Apache Ossie commit and a missing capture this way before the tag.
- Merge commits need the co-author trailer too: one merge commit without it fails `co-author` and costs a new branch (#1104). A link for merging or tagging is given only when CI is green, with the full SHA; the tag link comes prefilled (tag, target, title).
- Permission denials match words in the whole `gh api` command, body included: `ruleset`, `releases`, `merge` and others are refused even inside an issue text. Never reword to get past a denial: hand the maintainer the exact text to create, or ask for that one command. Prepare issue texts early so a denial does not block the plan.
- The capture of `conformance/compat/<version>` belongs to the version just tagged (CS-6.1, release checklist), not to the next implementer; open its issue and session right after the tag.
- The assets workflow ran before the CI of the tag commit ended and failed (fixed by CI-4.6); after a tag, watch both release workflows to the end before calling the version closed.
- Plan only what is specified: a roadmap row that names unspecified work (financial statements, `menura test` in 1.9.0) is moved with rule 11 before the version opens, never carried into the tag week.
- Apache Ossie in full (P10, #1125): a model or query Apache Ossie defines is accepted natively; an extension only for what it does not specify. Check every new deviation against that rule.
- What worked: one small session per job with its whole scope in the first message; the pre-tag check of rule 12 caught two defects, a stale Apache Ossie commit and a missing capture before 1.8.0 shipped, with no patch release.
- The maintainer wants simple Spanish, one action at a time, a link only when it is ready to use, and full links (prefilled for a tag). A link to a pull request still running reads as "merge this": do not give one.
- Before every tag, read `expected-failures.yaml`: 1.8.0 shipped with three Apache Ossie cases it had promised, because nobody compared `fixed_in` with the version (now OSS-2.4c). Before writing that an issue fixes a suite case, run the case against the rule in detail: #1123 first claimed cases its rules could not pass.

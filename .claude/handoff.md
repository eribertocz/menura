# Hand-over of the specification session

Rewritten whole at every hand-over (WF-11.2), at most one page. Read it after `AGENTS.md`,
then [lessons.md](lessons.md). Implementation sessions do not read it.

**Written on 2026-12-26, after the 1.8.0 tag.**

## Released

1.8.0, tag `v1.8.0` on `bf1ac61a`, 2026-12-26, shipped early (7.2a rule 2) after the pre-tag
check of 7.2a rule 12: Layer 2 completion, `grouping_sets`, the coverage gate (CS-2.6h,
`spec/review-only.txt`), Apache Ossie at `f756246`, the `generated-inputs` defects (#1107), the
compatibility capture of 1.7.0. `release-distribution` passed; `release-assets` started before
the CI of the tag commit ended and passed on a re-run (CI-4.6 fixes the cause). The capture of
`conformance/compat/1.8.0` is PR #1128 (#1127); once it merges, release checklist 9 to 12 remain.

## Next version: 1.9.0, target 2027-01-07, Apache Ossie standard only, not started

Decided on 2027-01-01: no extension enters 1.9.0. The maintainer starts its session.
Order: #1131 (tracked commit `409d704` or later, suite reader CS-4.4) first. Then #1072
(E0F-5b), then #1142 (`TRY_CAST`), in that order; #1123 (SQN-2.9 to 2.11, 3.4a, 4.9a) beside
them; #1139; #1133; #1140; #814; #1120, then #1138 (same workflow file, never together).
After #1120 the maintainer requires only `all-checks`, #921 closes, and a specification pull
request adds its CI-1 row. Done means: every case of the newest suites passes.
Out: PRM (#1092 to #1094), an extension, 1.11.0 tentative; #1018 (PR #1046), #1102, #813 and
#815 in 1.10.0. Financial statements (1.10.0) need the maintainer's approval by name (P10).

## Neighbors, read on 2027-01-01

| Neighbor | Pinned | Last published |
|---|---|---|
| Apache Ossie | suites at `f756246` | `409d704` (2026-12-31); 226 of 236 cases pass; no new release; no ontology query, no permissions |
| DuckDB | 2.0.1 | checked by #1026 on 2026-12-23 |
| ClickHouse | 26.3.80.13 | checked by #1026 on 2026-12-23 |
| ornis | 0.1.1 | 0.2.3 (#850, 2026-12-28) |

## Open items

- #921: the ruleset of `main` requires none of the 29 checks; replaced by `all-checks` in 1.9.0.
- `mutants-full`: its first run (2026-12-28) was cut off without a score; #1140, before the tag.
- Open questions: multi-word `CAST` types (E0F-9.1 against E0F-11.1); Ontology #1207 for Layer 4.

## Requests to other modules

- `ornis` (#850) and Accipiter (#863): a scheduled task checks both every 12 h.
- Ceyx and Accipiter wait for PRM; the maintainer tells them it has no date.

## Maintainer decisions since the last hand-over

Compatibility (P11, decision 0010): nothing is removed in 1.x; every removal is in roadmap row
2.0.0 (#1134); #1133 (1.9.0) corrects the warnings that still say 1.0.0.
Apache Ossie in full and natively (P10): a custom extension only for what Apache Ossie does not specify; deviations that reject a model Apache Ossie defines go in 1.10.0. Reply in Spanish, short; platform answers in one English block. No patch release: nothing
pending at the tag (7.2a rule 12). A merge link only when CI is green, with the full SHA; the
tag link prefilled. Root fixes only; Apache Ossie standard first.

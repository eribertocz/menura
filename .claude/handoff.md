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

## Next version: 1.9.0, target 2026-12-31, specified, implementation not started

The maintainer starts a 1.9.0 implementer session; this session prepares, never implements.
Issues: #1092, #1093, #1094 (PRM; their contract paths go into `.github/contract-paths.txt`
first through a small issue, WF-6.3a), #1018 (PR #1046 open), #1102, #1072, #813, #814, #815,
#1120 (CI-3.3a `all-checks`, CI-4.6, T17a verified downloads; after it, the maintainer requires
only `all-checks` and #921 closes, and a specification pull request adds its CI-1 row),
#1123 (SQN-2.9 `NATURAL` between derived relations, SQN-4.9a order completed for a limit; it
sets `query/join_without_measures#7` to 1.10.0). Financial statements and `menura test` are in
1.10.0, with the Apache Ossie in full review of the deviations (P10, #1125).

## Neighbors, read on 2026-12-26

| Neighbor | Pinned | Last published |
|---|---|---|
| Apache Ossie | suites at `f756246` (2026-12-26) | `f756246`; 8 pending cases listed |
| DuckDB | 2.0.1 | checked by #1026 on 2026-12-23 |
| ClickHouse | 26.3.80.13 | checked by #1026 on 2026-12-23 |
| ornis | 0.1.1 | 0.1.1 per #850 |

## Open items

- #921: the ruleset of `main` requires none of the 29 checks; replaced by `all-checks` in 1.9.0.
- `mutants-full` has never run (weekly); check its first run before the 1.9.0 tag.
- Open questions: multi-word `CAST` types (E0F-9.1 against E0F-11.1); Ontology #1207 for Layer 4.

## Requests to other modules

- `ornis` (#850) and Accipiter (#863): a scheduled task checks both every 12 h; no news.
- PRM rule IDs to post to the platform once 1.9.0 starts, as one block.

## Maintainer decisions since the last hand-over

Compatibility (P11, decision 0010): nothing is removed in 1.x; every removal is in roadmap row
2.0.0 (#1134); #1133 (1.9.0) corrects the warnings that still say 1.0.0.
Apache Ossie in full and natively (P10): a custom extension only for what Apache Ossie does not specify; deviations that reject a model Apache Ossie defines go in 1.10.0. Reply in Spanish, short; platform answers in one English block. No patch release: nothing
pending at the tag (7.2a rule 12). A merge link only when CI is green, with the full SHA; the
tag link prefilled. Root fixes only; Apache Ossie standard first.

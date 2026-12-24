# Hand-over of the specification session

Rewritten whole at every hand-over (WF-11.2), at most one page. Read it after `AGENTS.md`,
then [lessons.md](lessons.md). Implementation sessions do not read it.

**Written on 2026-12-24, after the 1.7.0 release.**

## Released

1.7.0, tag `v1.7.0` on `1f5b3a1a`, 2026-12-24, published by the maintainer after every check
on that commit passed, macOS included (CI-4.5). Apache Ossie first, no new extension: CON-6
compatibility policy, Layer 3 `filters` and result bindings, Ossie at `438b953`, `REGEXP_LIKE`,
row-policy nodes, join-branch summaries, model-size sweep and memory budget, model indexed per
handle (R12), property tests, fuzzing, coverage and mutation floors. Verify that
`release-distribution` and `release-assets` passed (release checklist steps 9 to 12).

## Next version: 1.8.0, specified, implementation not authorized yet

The maintainer authorizes 1.8.0 implementation sessions explicitly; none has started. It
opens on that authorization; its target date is the fifth day after (7.2a rule 2), and the
roadmap row says 2027-03-31 as an upper bound. Issues, in order: #997 first (it carries the
WF-6.3a scope allowance), then #992, #994, #995, #1001 then #1002, #1014, #810, #812, #998,
and #1018 and #1023 last. Before the #1018 and #1023 sessions start, the maintainer lists their
schema, example and corpus paths in `.github/contract-paths.txt` (WF-6.3a). #1001 moves the two
Apache Ossie cases of the 1.8.0 row to `fixed_in: "1.9.0"`; #995 removes the entries of the two
parenthesized-join cases it makes pass (OSS-2.4a).

## Neighbors, read on 2026-12-24

Dependency board: https://github.com/eribertocz/ornis/issues/28.

| Neighbor | Pinned | Last published |
|---|---|---|
| Apache Ossie | suites at `438b953` (2026-12-23) | `438b953`, read from the public git proxy |
| DuckDB | 2.0.1 | 2.0.1, checked by #1026 on 2026-12-23 |
| ClickHouse | 26.3.80.13 | checked by #1026 on 2026-12-23 |
| ornis | 0.1.1 | 0.1.1 per #850 (this session cannot read `eribertocz/ornis`) |

## Open items

- #921: required checks differ from the specification; the ruleset and `scripts/setup_repository.sh`
  (squash merging only, WF-6.1) are the maintainer's.
- #802 is listed in the 1.6.0 row but did not ship; the maintainer decides where it goes.
- #888 and #691: studies of old Apache Ossie commits, superseded by the 46 pending cases at `438b953`.

## Requests to other modules

- `ornis` (#850) and Accipiter (#863): no news; a scheduled task checks both every 12 h.
- Nucifraga #1008 and #1017: answered; 2.7 and 2.3 in 1.8.0; 2.12, 2.13, 2.14 in 1.9.0; 2.6 and
  2.2 in 1.10.0; 2.4, 2.10, 2.11 tentative 1.11.0. Their 1.9.0 specifications are not written.

## Maintainer decisions since the last hand-over

1.7.0 is Apache Ossie first; always the latest Apache Ossie, read online; no 1.8.0
implementation without authorization; Nucifraga requests are judged by what is good for the
platform; one session per job and read-only subagents (WF-6.9, WF-6.10); squash merging only;
macOS may be pending at merge, never at the tag; merge and tag links always with full SHA.

## Pending decisions

Where #802 goes; authorization of 1.8.0 implementation; whether 1.9.0 specifies the two moved Apache Ossie cases.

## To verify

Release checklist steps 9 to 12 on `v1.7.0`; then write the 1.9.0 specifications (events,
verified queries, metric tests).

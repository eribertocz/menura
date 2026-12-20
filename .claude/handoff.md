# Hand-over of the specification session

Rewritten whole at every hand-over (WF-11.2), at most one page. Read it after `AGENTS.md`,
then [lessons.md](lessons.md). Implementation sessions do not read it.

**Written on 2026-12-20, during 1.6.0.**

## Released

1.5.0, tag `v1.5.0`, 2026-12-19.

## Next version: 1.6.0

Implementation 2026-12-20 to 2026-12-24, freeze 2026-12-25, tag 2026-12-25 (7.2a rule 2;
earlier if the work ends early). Needs Apache Ossie at development commit `c964cb7` (not
published; moved from `d4a0393` by #736), DuckDB 2.0.1 (published), ClickHouse 26.3 (published), `ornis` 0.1.0 (promised
2026-12-23). Issues, in order:
1. Filter terms for Accipiter: done (#876, spec #866, #872, #878).
2. Quality checks: done (#873).
3. Layer 2 joins: #879 (spec #762 merged).
4. Release for users: #880 (groups #797, #798; spec #775 merged). Threat model #799: specification.
5. Neighbor alignment: #881 (E1-4.10, ClickHouse 26.3.80.13); Apache Ossie `c964cb7`: #736, then
   its implementation issue.

## Neighbors, read on 2026-12-19

Dependency board: https://github.com/eribertocz/ornis/issues/28 (no row waits for Menura).

| Neighbor | Pinned | Last published | Next version needs |
|---|---|---|---|
| Apache Ossie | model `osi-0.1.1-rc1`; suites at `d4a0393` | `osi-0.1.1-rc1`; `0.3.0-incubating` planned, no date | Layer 2 join suites at `d4a0393` |
| DuckDB | 2.0.1 | 2.0.1 (2026-11-20), LTS to 2027-10-22 | 2.0.1 |
| ClickHouse | 26.3.71.3 | 26.3.80.13 (2026-12-19) | 26.3; move the pin to 26.3.80.13 |

## Open items

- SQJ-7.5 (summaries for join branches) deferred to 1.7.0, #893; exempt until then.
- DEV-11 (object dataset source at `c964cb7`) to specify in 1.7.0 (#884); exempt until then.
- #800 (property tests, fuzzing, coverage) needs specification and a `deny.toml` approval; may
  move to 1.7.0. #801, #805: specification work for 1.6.0. #802 is the maintainer's.
- After #869 merges: add `"filter_terms": []` to the compiled-plan example and a valid corpus
  case, and remove the PLN-9 exemptions.
- PR #868 is superseded by #870 and still open (closing it was denied).

## Requests to other modules

- `ornis` (#850): runner rules adopted as CI-6, issue sizing as WF-4, five-day cycle as 7.2a
  rule 2, the version hand-over as WF-11. The single repository-wide `concurrency` group was
  not applied (reason on #850).
- Accipiter (#863): `filter_terms` accepted for 1.6.0, first.

## Maintainer decisions since the last hand-over

1.6.0 reduced to five areas plus specification; #863 first; macOS may be pending at merge but
never at the tag (CI-4.5); no change of plan, scope or release order without explicit approval.

## Pending decisions

Whether the filter list of the new Apache Ossie line (#809) also enters 1.6.0; the maintainer
put #736 in 1.6.0 on 2026-12-20 and decides #809 once the failing cases are known.

## To verify

The comments on #850 and #863 newer than 2026-12-20 (two comments were denied and not posted).

# Handover of the specification session

This file is for the specification session. It says how a session starts and keeps the status
it must record. Implementation sessions do not read it (AGENTS.md section 2).

## How a specification session starts

1. Read `AGENTS.md` and this file.
2. **Neighbors (WF-10.2).** Before any other work, read for every neighbor (WF-10.1) its last
   published version, the notes of that version and its roadmap. Take each version from what
   the neighbor published (a tag or a release), never from memory. Write the result in
   [Neighbor status](#neighbor-status), with the date, and what the next version of Menura
   needs from each neighbor.
3. If a neighbor's published version answers something Menura asked for, or changes what a
   planned version needs, tell the maintainer at once, with the effect on the plan and a
   recommendation (WF-10.5).
4. **Request issue (WF-10.6).** Read every comment of #850, the request issue of the platform
   installer `ornis`, and answer there.
5. **Dependency board (WF-10.7).** Read eribertocz/ornis#28. For every yellow or red row where
   Menura is the module others wait for, deliver or answer on #850 with a new promised version
   and date, and tell the maintainer.
6. **Needs and promises (WF-10.8, WF-10.9).** Check that roadmap section 7.2b lists what Menura
   needs from other modules and what it offered them. When a promised version or date changes,
   say it on #850 the same day.
7. Then continue with the open issues and pull requests.

The neighbors are read again before the plan of a version is presented, before a version
ships, and when a watch reports a change of a neighbor (WF-10.3). The first line of every
version's plan names the neighbor versions it needs and whether each is published (WF-10.4).

## Neighbor status

**Read on 2026-12-19.** Next version of Menura: 1.6.0 (Layer 2 joins).

| Neighbor | Pinned by Menura | Last published version | Notes and roadmap read | Next Menura version needs |
|---|---|---|---|---|
| Apache Ossie | Model: tag `osi-0.1.1-rc1`. Query interfaces and suites: development commit `d4a0393` (OSS-1.1) | Tag `osi-0.1.1-rc1`; no release is published on its release page | The next planned release is `0.3.0-incubating`, with no date. Since 2026-12-07 the development line changed Layer 3 filters to a list (#878), result bindings (#881, #778), structured table sources (#704), `GREATEST` and `LEAST` with NULL (#933), opaque `OSSIE_SQL_2026` dialect entries (#868), and ontology names (#850). The watch issue #736 is open | 1.6.0: the Layer 2 join suites at the tracked development commit, which is not a published version |
| DuckDB | 2.0.1 | 2.0.1, published 2026-11-20; the 2.0 line is long-term support until 2027-10-22 | 2.0.1 is a bug-fix release. 2.0.0 made integer division by zero an error instead of NULL; Menura's division already returns NULL on zero (DEV-6). 2.0.2 is planned for 2027-01-13 and 2.1.0 for the first half of 2027 | 1.6.0: DuckDB 2.0.1 (published) |
| ClickHouse | 26.3.71.3 (26.3 long-term-support line) | 26.3 line: 26.3.80.13, published 2026-12-19. Latest long-term-support line: 26.8.70.13. Latest stable: 26.11.25.11 | The 2026 roadmap covers the query engine (materialized CTE, cost-based join optimizer), storage and interfaces. 26.11 lists backward-incompatible changes, among them `toStartOfInterval` returning the argument's type | 1.6.0: ClickHouse 26.3 (published); the pin is nine patches behind its line |

## Request issue and dependency board

**Read on 2026-12-20.**
- **#850:** `ornis` answered the three open questions (the checksums file may list other files;
  a usage message is one JSON Lines record; signing on tag push is the expected identity), to be
  applied when #775 is revised. Its platform rules are adopted: shared runners as CI-6 (#854,
  #856, #858), issue sizing as WF-4.1 and WF-4.2 (#860), and the five-day version cycle in 7.2a
  rule 2. The single repository-wide `concurrency` group was not applied; the reason is on #850.
- **eribertocz/ornis#28:** no row has Menura as the module others wait for. Menura's one need,
  `ornis` 0.1.0 by 2026-12-25 (target of 1.6.0), is promised for 2026-12-23.
- **1.6.0:** opens on 2026-12-20 (the maintainer moved it a day earlier); implementation until 2026-12-24, freeze on 2026-12-25. Area 5, neighbor alignment: E1-4.10 follows Apache Ossie's default NULL placement (#761); the ClickHouse image moves to 26.3.80.13 in the implementation; moving the tracked Apache Ossie commit past `d4a0393` (#736) waits for the maintainer's decision, because that line changes Layer 3 filters to a list, which is planned for 1.7.0 (#809).

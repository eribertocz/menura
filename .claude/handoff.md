# Hand-over of the specification session

Rewritten whole at every hand-over (WF-11.2), at most one page. Read it after `AGENTS.md`,
then [lessons.md](lessons.md). Implementation sessions do not read it.

**Written on 2026-12-21, after the 1.6.1 release.**

## Released

1.6.0, tag `v1.6.0` on `9ff29d35`, and 1.6.1, tag `v1.6.1` on `ac7b6433`, both 2026-12-21.
1.6.0 attached no files: its static-link check rejected `statically linked`. 1.6.1 fixes that
and the `ornis` archive extraction (#917); its build, signatures and checksums pass, but
`ornis-delivery 0.1.0 check` fails DLV-4, so nothing is attached either (see Open items).
Accipiter uses 1.6.1 from source. Content of 1.6.x:
Layer 2 joins along `ManyToOne` (SQJ), filter terms in the compiled plan (PLN-9, for
Accipiter), release archives, wheels, checksums, SBOM and signatures, `menura --version`,
threat model, required checks owned by the specification, Apache Ossie line `c964cb7`.

## Next version: 1.7.0, not specified yet

The maintainer decided on 2026-12-20 that WF-11.1 does not apply at this hand-over: the 1.7.0
plan is not clear enough to specify. The next session first proposes the 1.7.0 plan to the
maintainer, then specifies it and creates the issues by area (WF-4.1). Its five-day dates are
set when it opens (7.2a rule 2); the roadmap row says 2027-02-28 as an upper bound.
Candidates already open: #800 (property tests, fuzzing, coverage, mutation; moved from 1.6.0),
#806, #808, #809, #811 (audit of 2026-12-14), #893 (SQJ-7.5, exempt until then), DEV-11
(object dataset source, #884 closed, rule still exempt), #888 (Apache Ossie cases at `c964cb7`).

## Neighbors, read on 2026-12-20

Dependency board: https://github.com/eribertocz/ornis/issues/28 (DEP-4 met; DEP-14, Accipiter
0.5.0 wants Menura 1.6.0 by 2026-12-23, is met).

| Neighbor | Pinned | Last published |
|---|---|---|
| Apache Ossie | model `osi-0.1.1-rc1`; suites at `c964cb7` | `osi-0.1.1-rc1` |
| DuckDB | 2.0.1 | 2.0.1, LTS to 2027-10-22 |
| ClickHouse | 26.3.80.13 | 26.3.80.13 |
| ornis | 0.1.0, archive SHA-256 pinned (#907) | 0.1.0 |

## Open items

- **Release files.** `ornis` CMP-6 and `identity.rs` hold `release_workflow: None` for Menura,
  so DLV-4.3 rejects every Menura signature. Asked on #850 (comment 7898512483) to record
  `.github/workflows/release-distribution.yml` and publish the `ornis` release that carries it;
  the next Menura version pins it. Never tag again before that `ornis` release is pinned.

- #797 (supply chain): implemented by #896 except two criteria not verified here (no
  `cargo deny` in the session container): no permanent `cargo deny` warning, and the baseline
  check against the last tag. Verify, then close or split.
- #802 (separate session identity) is the maintainer's and did not ship in 1.6.0, though the
  1.6.0 row of 7.2 lists it (7.2a rule 11): move it to a later row once the maintainer decides.
- PR #868 is superseded by #870 and still open: only the maintainer can close it.
- #863 (Accipiter) is delivered by #876; the requester closes it.

## Requests to other modules

- `ornis` (#850): gave the archive SHA-256 of 0.1.0. A scheduled task checks #850 every 12 h.
- Accipiter (#863): `filter_terms` shipped in 1.6.0.

## Maintainer decisions since the last hand-over

#800 moved to 1.7.0; tag 1.6.0 as soon as complete (after `ornis` 0.1.0); 1.6.1 patch for the
release check; no 1.6.2 now (Accipiter works with 1.6.1); no 1.7.0 specification at this
hand-over. Standing: macOS may be pending at merge, never at the tag
(CI-4.5); no change of plan, scope or release order without explicit approval.

## Pending decisions

Where #802 goes; the 1.7.0 plan; whether #809 (Apache Ossie `filters`) enters 1.7.0.

## To verify

The `ornis` answer on #850 about DLV-4; `cargo deny --locked check` on `v1.6.1`.

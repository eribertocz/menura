# 0010 Backward compatibility by major version

## Context

On 2026-12-27 the owner set one rule for every project of the platform:

1. Up to and including 1.0 there is no backward compatibility, without exception. What is replaced is removed in the same
   version, with all its code and no converter; the old form is an ordinary error that gives the
   file, the line and what to write.
2. After 1.0 there is. What is replaced keeps working, with a warning that names the new form,
   until the next major version. Only a major version removes, announced at least one minor
   version before, and then all the old code is deleted.
3. Always: user data is never lost by an upgrade, and what another project reads has its own
   version and never breaks without a new one and prior notice.

Menura is past 1.0.0, so points 2 and 3 govern it. CON-6 (1.7.0) already said most of it.

## Decision

1. The rule is principle P11 and is mandatory.
2. Nothing is removed in 1.x. The row of 2.0.0 in roadmap 7.2 lists every removal.
3. Removal covers the reader, the warning, the `migrate` rewrite, the alias and the tests
   (CON-6.1a). `migrate` stays: it is a public command of 1.x.
4. A deviation from Apache Ossie whose removal changes a result waits for 2.0.0. The text of
   section 4.6 of 2026-12-26 (#1125), which removed every such deviation in 1.10.0, contradicted
   the rule and is corrected.
5. What is still experimental, at contract version `0.x` (the ontology, decision 0008), follows
   point 1 until its own contract reaches 1.0.0, included (CON-6.1b). This supersedes the end of
   decision 0008 item 9: when Apache Ossie defines an ontology query, Menura's own is removed in
   the release that adopts it, not deprecated, if its contract is still at `0.x`.
6. 2.0.0 is clean (owner, 2026-12-27): it keeps no backward compatibility with 1.x. The former
   rule that a Menura major version also accepts the previous major version of an input
   contract contradicted this and is deleted (CON-6.1, architecture section 3.3 item 3). The
   compatibility suite starts again at each major version (CS-6.1).

## Consequences

- The binary alias `semantic-compiler` gets a warning, which it lacked.
- The messages of `WCAT-05`, `W0C-02` and `WQRY-01` must say 2.0.0; they still say 1.0.0.

## Rules changed

P11 (new), CON-0.5, CON-6.1, CS-6.1, architecture section 3.3, CON-6.1a and CON-6.1b (new), CON-6.2, section 4.6, roadmap 7.2 and 7.2a
rules 8 and 10.

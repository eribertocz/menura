# 10. Threat model

What Menura protects, which inputs an attacker may control, what the compiler guarantees under
hostile input, and which rule and check enforce each guarantee. This chapter adds no compiler
behavior: every guarantee is a rule of another chapter, named here. The rules `THR-*` are process
rules, checked by review.

## THR-1 Assets

- **THR-1.1** **Assets.** Menura protects four things: (1) rows and fields that the security
  context is not authorized to see (P9); (2) the content of the compiled plan, which holds policy
  conditions and the names of datasets the user may not see (SCY-4a.1); (3) the availability of
  the host process that calls the core; (4) the integrity of the generated SQL, whose text holds
  only identifiers from the model and the catalog and constants of closed sets (PLN-2.1).
- **THR-1.2** **Out of scope.** The host's authentication of users, the executor and the database
  engine's own access control, side channels such as timing, and the build and release supply
  chain (CI-5 and the `dependencies` check) are outside this threat model.

## THR-2 Trust boundaries

Every input is untrusted in its **form**: whatever its bytes, the core returns a document or a
coded error (THR-4.1). Inputs differ in whether their **content** is authoritative.

- **THR-2.1** **Query.** Its content comes from end users or their agents, through the host
  (ARC-6.2). It is untrusted in form and content: every reference is authorized (E2-4) and every
  value is a bound parameter (THR-4.4).
- **THR-2.2** **Security context.** The host builds it after it authenticates the user. The core
  cannot verify identity, so its roles and attributes are authoritative; a host MUST never let an
  end user write them. Its form is untrusted: a repeated member is invalid JSON (CON-1), an
  undeclared attribute is ignored (SEC-3.2a), and attribute values reach SQL only as bound
  parameters (SEC-3.5). Every executable compilation needs one (SEC-3.1).
- **THR-2.3** **Model.** Modelers write it. Its access grants are authoritative: a modeler can open
  data, and two datasets over one `source` are protected independently (SCY-3.1a, warned by
  `W0C-42`). Its form is untrusted: safe YAML loading (E0A-2.2), bounded alias expansion and
  nesting (E0A-2.4), bounded expression depth (E0F-2.2) and bounded identifiers (E0D-1.2).
- **THR-2.4** **Catalog schema and catalog state.** The catalog producer writes them from the
  database. Their physical facts are authoritative (CAT-4.4); their form is untrusted: structural
  validation (CAT-3.1) and closed objects (CON-1). An invalid catalog state is ignored with a
  warning (ARC-5.2).
- **THR-2.5** **Load and compile options.** The host chooses them; they are authoritative and MUST
  never come from an end user. `grant_authenticated_to_all` widens access and is recorded in every
  plan (DEV-4); the `actor` option is authenticated by the host (PLN-6.8).
- **THR-2.6** **Delivery forms.** The CLI and `menura-mcp` serve modelers and developers, never end
  users (ARC-6.2). An MCP client may send any bytes; the session survives them (ARC-6.6).

## THR-3 Attackers

- **THR-3.1** **End user.** Controls the bytes of a query, including its SQL text, through the
  host. Wants rows or fields outside policy, the existence of objects it may not see, a policy
  condition, injected SQL, or a crash or exhaustion of the host.
- **THR-3.2** **Careless or hostile author.** Controls the bytes of a model, catalog schema or
  catalog state given to `validate`, `load` or `migrate`. Wants a crash or exhaustion of the host.
  What its grants open is its authority, not an attack (THR-2.3).
- **THR-3.3** **Plan reader.** Anyone who receives a compiled plan, explanation or compile error
  that the host should have kept. Wants policy conditions and hidden dataset names.

## THR-4 Guarantees

Each guarantee names its rules and the check that enforces them. A guarantee without an automated
check says which issue adds one.

- **THR-4.1** **No abort.** No input ends the calling process: every failure is a typed, coded
  error (Q2) in safe code (Q1). A compiler defect is `E_INTERNAL`, never a crash, and a case or
  fuzzing run that produces it fails (PLN-5.1a). Recursion over input depth is bounded before the
  tree is built (E0F-2.2, E0A-2.4, E1-4.5). Content problems, invalid UTF-8 included, are
  diagnostics (ARC-5.10, E1-2.2), and the MCP session survives a malformed line (ARC-6.6).
  Checks: `lint` (Q2), `unsafe` (Q1), `conformance` (cases at and beyond each bound) and
  `conformance-wrappers` (ARC-6.6); from 1.7.0 the fuzz targets of T11 and T12, run by
  `generated-inputs` and replayed by `properties`.
- **THR-4.2** **Bounded time and memory.** The core bounds expression depth at 256 (E0F-2.2),
  YAML alias expansion at 1,000,000 added nodes and nesting at 255 levels (E0A-2.4), identifiers
  at 128 characters (E0D-1.2) and MCP input lines at 64 MiB (ARC-6.6). Compile time grows at
  most linearly with the query (R3), meets R1 and R2 on the reference model, and from 1.7.0 grows
  linearly with model size within the memory budget (R8 to R14). Checks:
  `conformance` (the bounds) and `benchmarks` (R1 to R3, R8 to R14). The core sets no other bound: a host
  that accepts documents from untrusted parties limits their size before it calls the core. Until
  1.7.0, cost that grows faster than the model, and the size of SQL produced by row policies over
  diamonds of relationships, are not bounded (#811); catalog schemas are read whole (#815).
- **THR-4.3** **No row or field outside policy.** Nothing is accessible without authorization
  (P9, SCY-1). Every referenced dataset, field and metric is authorized (E2-4.1 to E2-4.3);
  restrictions protect source columns (SCY-3.1a). Row policies are injected over every `Scan`
  before E5 and never removed, weakened or moved (E4-6.1), evaluated as E4-6.2 states and
  propagated through relationships (E4-6.5), for every read (E2-4.9). Checks: `conformance` and
  `rule-coverage`; from 1.7.0 `properties` and `generated-inputs` (T6, T7), and the row-policy
  check after E5, which recognizes policy nodes by type (E4-6.11, E5-6.1).
- **THR-4.4** **No value concatenated into SQL.** Every value from the query or the security
  context is a bound parameter (PLN-2.1, SEC-3.5, E4-6.9, E6-4.2, SQJ-8.1); literals come only
  from closed or validated sets (E6-4.11); identifiers are always quoted (E6-4.3) and contain no
  control character (E0D-1.2, E1-2.2). Checks: `conformance` (golden SQL and execution on DuckDB)
  and `conformance-clickhouse` (E6-7.3).
- **THR-4.5** **Plan confidentiality.** The compiled plan, its explanation, warnings and compile
  errors are confidential to the host and the executor (SCY-4a.1, ARC-6.2). An unauthorized
  object is reported exactly as a nonexistent one (E2-4.4), and the model description lists only
  authorized objects (DSC-3.1). Checks: `conformance` (E2-4.4, DSC-3.1). Keeping the plan from end
  users is the host's obligation, enforced by deployment, not by the core (ARC-6.2).

## THR-5 Security fixes and reporting

- **THR-5.1** **Supported versions.** Only the latest minor version, in its latest patch, receives
  security fixes (7.2a rule 7).
- **THR-5.2** **Security releases.** A security fix ships as a patch release of the latest minor
  version, without waiting for the target date. When `main` holds an unreleased feature, so that
  7.2a rule 6 forbids a patch, the fix ships by tagging the next minor version early (7.2a
  rule 7). Its release notes list the fix (7.2a rule 10).
- **THR-5.3** **Security policy file.** The repository's `SECURITY.md` states: the private
  reporting channel, which is GitHub private vulnerability reporting of this repository, never a
  public issue; the response time, an acknowledgement within 7 days of a report; and the supported
  versions of THR-5.1.

## THR-6 Audit 2026-12-14

Every security or hostile-input finding of `spec/audits/2026-12-14.md`, with the guarantee that
covers it and the issue that fixes it.

| Finding | Guarantee | Fixed by |
|---|---|---|
| B.01, C.02, D.01, E.01 (deep expressions abort) | THR-4.1, THR-4.2 | #781, #782 (E0F-2.2, E1-4.5) |
| B.02, C.01, E.02 (alias expansion exhausts memory) | THR-4.2 | #781, #782 (E0A-2.4) |
| D.16 (invalid UTF-8 or long line ends `menura-mcp`) | THR-4.1, THR-2.6 | #781, #782 (ARC-6.6) |
| E.03, E.04, E.05 (`E_INTERNAL` from valid input) | THR-4.1 | #790, #791, #779 |
| E.07 (repeated members; last role wins) | THR-2.2, THR-4.3 | #784, #785 (CON-1) |
| E.06 (second dataset over one source opens rows) | THR-2.3 | #787, #788 (SCY-3.1a, `W0C-42`) |
| E.10 (control character in an alias) | THR-4.4 | #790, #791 (E1-2.2) |
| B.12, B.16 (policy nodes recognized by position) | THR-4.3 | #808 (E4-6.11 to E4-6.13, E5-6) |
| C.03, C.04, E.08 (cost grows faster than the model) | THR-4.2 | #811 (R8–R14, E4-6.5c, E6-4.12, E6-4.14) |
| E.14 (catalog schema memory) | THR-4.2 | #815 |
| A.01, C.08 (no fuzzing; security mutants survive) | THR-4.1, THR-4.3 | #800 |
| D.02 (no threat model) | THR-1 to THR-4 | this chapter (#799) |
| D.04 (no `SECURITY.md` or security releases) | THR-5 | THR-5 here; the file by an implementation issue |
| D.03 (sessions share the maintainer's identity) | THR-1.2 (governance) | #802 |
| D.05, D.06, D.07, D.08, D.14, D.19 (supply chain) | THR-1.2 | #775, #797 |
| D.09, D.10, D.11, D.12 (contract compatibility) | none (not security) | #803, #806 |
| D.13, D.17, D.18 (documentation) | none (not security) | #798, #804 |
| D.15 (observability) | none (not security) | #815 |

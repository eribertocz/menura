# 7. Roadmap

Versions follow Semantic Versioning. Before 1.0.0, any minor release may change contracts. From
1.0.0 on, contracts follow the evolution rules of section 3.3.

Each release closes one gate: its stage is merged and every conformance test passes.

## 7.1 Path to the MVP

The stages E0–E6 stay as specified. The order below reaches a minimal end-to-end compilation
before any optimization: summaries and evidence-based rewrites come only after simple queries
already run correctly on DuckDB.

| Version | Content | Usable result |
|---|---|---|
| 0.1.0 | Contracts (schemas, examples), repository, CI with boundary rules A1–A6 and standards | Contracts can be validated |
| 0.2.0 | E0: load and validate model, catalog and extensions | `menura validate` |
| 0.3.0 | **Minimal vertical slice:** E1–E4 and E6 for a single-branch wide-table query (dimensions, base metrics, filters, access and row policies), no E5 rewrites | First correct, secure SQL executed on DuckDB |
| 0.4.0 | E3 complete (paths, reachability, anchors), joins with deduplication, row-policy propagation, E4 stitching of several branches, derived metrics | Multi-dataset queries |
| 0.5.0 | SQL form (Layer 2 single-relation subset), additivity and population | Both query forms; balances |
| 0.6.0 | E5: evidence-based rewrites and summary selection | Faster plans, same results |
| 0.7.0 | Lineage, audit record, cache key, `describe`, `explain`, integrity checks | Full outputs; Layer 3 suites block from here (OSS-2.3) |
| 0.8.0 | Context modifiers: period to date, prior period, share of total; the model-dependency contract and `menura diff` (F33) | Time intelligence; impact analysis |
| 0.9.0 | Python package, CLI complete (`migrate` included), `menura-mcp` with tool parity (ARC-6.1), performance targets (R1–R3); a smoke test with one external agent or client that uses only public interfaces (discover, compile, a typed error, a refused metric), with a deterministic stub in CI, which never blocks a release | Release candidate |
| **1.0.0** | **MVP.** Every gate of 7.1a passes; contracts frozen at major version 1; a published compatibility matrix per implementation and channel, backed by suite results, never a universal claim | Production use |

## 7.1a Gates

Every version closes only when its gates pass in CI; 1.0.0 needs all of them.

| Gate | Verifiable criterion |
|---|---|
| Conformance | The rules of the version are added to the coverage scope (CS-2.6: whole files, or the rules of its slice before 1.0.0) and every rule ID of the scope has a passing case or check (T1); Apache Ossie suites match `expected-failures.yaml` (OSS-2.4) |
| Security | Every case of `e2-*` authorization and `e4-*` row-policy rules passes, including denied access, exemption, propagation, policy preservation in summaries, and unauthorized names reported as `E_NAME_NOT_FOUND`; no plan in the suite contains a query or attribute value outside its parameters |
| Determinism | Property tests compile every suite case twice, in separate processes and with shuffled input key order, and get byte-identical plans and hashes (`sql`, `parameters`, `cache_key`, plan and audit hashes). The other output documents are compared as data, except for what the specification defines from the input text: `line` and `column` of a location, the document order of diagnostics (E0-4.3) and of migration changes (MIG-3.4), and the member order of the migrated model (MIG-3.3) |
| Compatibility | Every contract example validates; every schema change bumps its version (A5); documents of the previous minor versions are still accepted |
| Execution | Every `plan` case executes on DuckDB with non-default session settings and returns its expected rows (E6-5.4) |
| Performance | R1–R3 (from 0.9.0) |

## 7.1c Version slices before 1.0.0

Each version before 1.0.0 compiles only the queries of its slice. A query outside the slice is
rejected, never answered partially or without a rule it needs (above all a row policy).

| ID | Rule |
|---|---|
| VS-1 | **0.3.0 slice.** A wide-table query whose metric components, dimensions, filters and `time_grains`, `date_range` and `order_by` fields all belong to **one dataset** (its home dataset), with no `paths`; metrics without the derived, additivity, population or context extensions; dimension-only queries on one dataset; the home dataset's access, field restrictions and its own row policies. A home dataset that reaches, through many-to-one steps (E4-6.5), another dataset that declares `row_access` needs propagation, so it is outside the slice. This is decided from the model alone, whatever the user's roles, so that the answer never depends on policies the user does not hold. |
| VS-1b | **0.4.0 slice.** Every wide-table query is in the slice, with these exceptions: an element that needs additivity or population (0.5.0) or a context metric (0.8.0); the SQL form, detected as VS-2 states; and `compile` with `audit: true`, which returns `E_NOT_YET_SUPPORTED` before every other check (it wins over every row of E2-5), with `location` `null` because the option is not part of an input document, until VS-1e adds it. Several datasets, `paths`, derived metrics and row-policy propagation are in the slice. |
| VS-1c | **0.5.0 slice.** Every query is in the slice, in either form, with two exceptions: an element that needs a context metric (0.8.0), and `compile` with `audit: true`, rejected as VS-1b states until VS-1e adds it. The SQL form within the E1-4 subset is in the slice, and so are metrics with an `additivity` declaration (`non_additive` or `semi_additive`) and the populations they read. A SQL construct outside E1-4 is `EQRY-05`, never `E_NOT_YET_SUPPORTED`. |
| VS-1d | **0.6.0 slice.** The slice of VS-1c, unchanged: E5 changes plans, never which queries compile or their results. Without a catalog state, E5 applies only the rewrites that need no evidence (E5-2.1: E5-3.1, E5-3.4, E5-3.6); with one, also E5-3.2, E5-3.3 and E5-3.5 (E5-4). |
| VS-1e | **0.7.0 slice.** The slice of VS-1d, with every output of the compiler: `compile` with `audit: true` (PLN-6), the `lineage` (PLN-4) and `explanation` (PLN-1) of every compiled plan, and the functions `describe` (DSC), `explain` and `integrity_checks` (CHK) of architecture section 3.5 are in the slice. The only exception left is an element that needs a context metric (0.8.0). `compile` with `audit: true` no longer returns `E_NOT_YET_SUPPORTED`: it returns the audit record with the compiled plan or with the compile error, and the plan and the error are those of the same compilation with `audit: false`. |
| VS-1f | **0.8.0 slice.** The slice of VS-1e with context metrics (CTX, E4-8): every query of the model and query contracts is in the slice, and `compile` never returns `E_NOT_YET_SUPPORTED`. |
| VS-2 | Outside the slice, `compile` returns `E_NOT_YET_SUPPORTED`, naming the capability and the version that adds it (table of 7.1), chosen and located as E2-5.4 states. Before 0.5.0, the SQL form is detected in E1, right after the JSON Schema check of E2-5 row 1 (`E_INVALID_QUERY`) and before `EQRY-05` and `EQRY-13`, so no SQL text is parsed before the version that adds the SQL form. Every other capability is detected after every check of E2 has passed (after E2-5 row 12b), so a query reports the same errors as it will in the version that supports it, up to that point. |
| VS-3 | Each later version widens the slice to the content of its row in 7.1. `E_NOT_YET_SUPPORTED` disappears at 1.0.0; what 1.0.0 does not support is rejected with the codes of 7.1b's table. |
| VS-4 | The conformance runner reports the query part of a case whose compilation returns `E_NOT_YET_SUPPORTED` as pending, never as passed or failed (CS-2.8), unless the case itself expects `error: E_NOT_YET_SUPPORTED`: such a case tests the slice boundary and is compared like any `error` case. |
| VS-5 | **Superseded by VS-1e in 0.7.0.** No version from 0.7.0 on applies this rule; its ID is kept so that earlier references resolve. Historical note, for 0.3.0 to 0.6.0: a compiled plan carried `producer`, `dialect`, `data_source`, `sql`, `parameters`, `result_schema`, `limits`, `warnings` and `cache_key` as PLN-1–PLN-3 state (`data_versions` was `null` without a catalog state). `lineage` and `explanation` were empty lists. `compile` with `audit: true` returned `E_NOT_YET_SUPPORTED`, checked before every other check (it wins over every row of E2-5), with `location` `null` because the option is not part of an input document. `describe`, `explain` and `integrity_checks` were added in 0.7.0. |

## 7.1b What 1.0.0 guarantees

| Guaranteed | Not supported in 1.0.0 (rejected with an error, never answered differently) |
|---|---|
| Every Apache Ossie 0.1.1 model loads (OSS-2.1), with declared deviations DEV-1–DEV-10 | Development-line models outside `ossie_format: development` |
| Wide-table queries with full Layer 3 semantics and its suites passing | Predicates on metric values, subtotals, row listings, per-metric filters |
| SQL form: Layer 2 single-relation subset (E1-4), exact semantics | `JOIN`, `HAVING`, CTEs, subqueries, set operators, window functions in SQL |
| Additivity, population, derived and context metrics; summaries over integer and decimal sums | Window metrics, ranking, top N per group; summaries over floats, holistic or semi-additive metrics |
| Dataset, field and row security, deny by default | Value masking |
| DuckDB SQL, deterministic, session-independent | Other dialects |
| Contracts frozen at major version 1 | — |

## 7.2 After the MVP

| Version | Target date | Content |
|---|---|---|
| 1.1.0 | Released | ClickHouse dialect |
| 1.2.0 | Released | Temporal validity (VAL, Mergus #639); the executor contract (EXE, Accipiter); `sql_metrics` in `describe` and `sources` in the model dependencies; SQL-form lookup by position |
| 1.3.0 | Released | Coverage grain and base relation of summary checks: integrity-checks contract 1.5.0 (Mergus #700) |
| 1.4.0 | Released | Apache Ossie development line d4a0393: relationship `cardinality` (OSS-5.3), and `display_name` and `extended_metadata` kept but not compiled (OSS-5.4) |
| 1.5.0 | Released | **Analytics and metadata.** Window metrics (moving windows, running totals), ranking and top N; a stable element `id` extension, so that `menura diff` reports renames, and the `business` metadata extension (unit, synonyms, owner, certification, translations) (Accipiter); DuckDB 2.0.1 (#746); the fixes of the audit of 2026-12-14: input bounds on nesting, aliases and MCP lines, duplicate JSON members, a warning for datasets that share a source with different protection, literal and identifier edges, policy propagation through source-column keys, simple upper-casing in the SQL form, a balanced query-filter conjunction, the SQL error order, one common type for the operands of `IN` and `BETWEEN`, and `describe` listing the functions `dependencies` and `diff` (#503) |
| 1.6.0 | 2026-12-25 | Five areas, one implementation issue each (WF-4.1): (1) **filter terms** of the compiled plan for Accipiter's audit masking (PLN-9, contract 1.5.0, #863), first, on `main` by 2026-12-23; (2) **Layer 2 joins** (F28): `JOIN` along `ManyToOne` relationships, then fan-out and chasm traps and the other join types, with their Apache Ossie Layer 2 cases (#762); (3) **release ready for users**: wheels, CLI archives, checksums, SBOM, signatures and the delivery check under the platform's C6 1.0 (#775), supply-chain hardening (#797), `--version` and the README quick start (#798), threat model and security policy (#799); (4) **quality checks**: the contract change check and code hygiene (#864, from #803 and #804); (5) **neighbor alignment**: the Apache Ossie development line (#736), the default NULL placement of `DESC` order items (#761) and the ClickHouse 26.3 pin. Specification only: #801, #802, #805. What is not complete on 2026-12-25 moves to 1.7.0 (7.2a rule 2) |
| 1.7.0 | Released | **Apache Ossie first.** No new extension (section 4.3, P10). Eleven implementation issues in five areas (WF-4.1): (1) **compatibility and Layer 3 `filters`**: the contract evolution and deprecation policy (CON-6, #938), then the Ossie `filters` list, the deprecated `filter` and the result bindings (#939), which make the 30 Layer 3 expected failures pass; (2) **Apache Ossie at `438b953`**: the tracked commit, the object `source` (DEV-11 removed), schema codes, the portability ladder, DEV-12 deprecated and the vendor token `MENURA` (#940), and `REGEXP_LIKE` with RE2 on both dialects (#941); (3) **plan safety**: row-policy nodes as a plan type checked after E5 (#942), then summaries for join branches (#943); (4) **scale**: the model-size sweep and memory budget (#944), then shared visible rows, short instance names and pruning of carried columns (#945), then a model indexed per handle so that compile cost depends on the query (R12, #953, split from #944 by #952); (5) **testing**: property tests and fuzzing (#946), coverage and mutation floors (#947). Specified in #948; from the audit of 2026-12-14: #800, #806, #808, #809, #811, #893, and #920. Fiscal and custom calendars, metric templates, query parameters and F35–F38 moved out on 2026-12-22 (7.4) |
| 1.8.0 | 2026-12-26 | **Layer 2 completion** (F28): CTEs and subqueries, `HAVING`, queries without `AGG`, subtotals of several levels in one request (F3; Ceyx, through Accipiter), in the SQL form and, through the extension `grouping_sets`, in the wide-table form (SQG-9; Nucifraga REQ-2.7, Ceyx RDM-5.4); `USING` joins, relations separated by commas and parenthesized joins (SQJ-2.2; `NATURAL` and `LATERAL` stay `EQRY-05`, SQJ-2.12, SQJ-2.13); semi-additive, context and window metrics in queries with joins (`EQRY-15` until then, SQJ-3.4); every type of the supported Rust surface extensible (CON-6.6a); contract files landing with their code (WF-6.3a), process rules checked by CI and what each case asserts (#997, #998); R9 on every sweep call and iterative plan walks (#1014); from the audit of 2026-12-14: #807, #810, #812. Two Apache Ossie cases move to 1.9.0: `NATURAL JOIN` inside `WITH` (`NATURAL` stays `EQRY-05`, SQJ-2.12) and a dataset whose source is a query (E0D-02). Before the tag: the gate of the coverage rules (CS-2.6h, #1096, #1103), Apache Ossie tracked at `f756246` (#1047), the defects found by `generated-inputs` (#1107: decimal list parameters on ClickHouse in the runner; a row policy that reads an unusable field, E0-4.2a), and the compatibility capture of 1.7.0 (#1112). Moved to 1.9.0: `describe` additivity (#1018). Shipped early, when every item was complete (7.2a rule 2) |
| 1.9.0 | 2027-01-07 | **Apache Ossie standard only** (P10; maintainer, 2027-01-01). No new extension. Needs Apache Ossie at `409d704` or later (development line, draft `0.3.0.dev0`; no official release is newer than `osi-0.1.1-rc1`), DuckDB 2.0.1 and ClickHouse 26.3 (published), `ornis-delivery` 0.2.3 (published). (1) **Every case of the newest suites passes**: the tracked commit and the suite reader (#1131, CS-4.4); numeric literals typed by the other branches (#1072, E0F-5b); `TRY_CAST` (E0F-11.3); `NATURAL`, a block without `FROM`, one-row scalar subqueries, an unread measure column and `LIMIT` without a total order (#1123, SQN-2.9 to SQN-2.11, SQN-3.4a, SQN-4.9a). (2) **Measurable tracking** (#814; OSS-2.4c, OSS-4.1a, OSS-4.3a, OSS-4.4a, OSS-4.5a). (3) **Defects**: `grouping_sets` answering `E_INTERNAL` (#1139), deprecation messages that name 2.0.0 and a warning for the alias `semantic-compiler` (CON-0.5, CON-6.2, #1133), the weekly mutation run (#1140). (4) **Delivery**: one aggregate required check, release assets that wait for the CI of the tag commit, verified downloads (#1120, #921), and C6 1.1 (CI-5.5, CI-5.8, #1138, `ornis`, #850). The date moved from 2026-12-31 by the maintainer's decision: no item was implemented by then. Moved out: the permissions document (PRM), an extension, to 1.11.0, tentative; #1018, #1102, #813 and #815 to 1.10.0 |
| 1.10.0 | 2027-05-31 | **Apache Ossie in full** (P10, section 4.6): every deviation reviewed; those that reject what Apache Ossie defines are removed, and those whose removal would change a result are deprecated until 2.0.0 (section 4.6). **Moved from 1.9.0:** `describe` states whether each metric adds and lists its Apache Ossie `desired_direction` (DSC-3.13, DSC-3.14, Nucifraga, #1018), the CI checks of the process rules (#1102), the executor kit (#813) and host-supplied observability (#815). **Extensions, each only if the maintainer approves it by name before the version opens (P10):** **Financial statements** (F39; Ceyx, through Accipiter): statement rows defined by the model over members, as sums, differences and ratios of named rows (profit and loss); events, verified queries aligned with Apache Ossie, and metric tests with `menura test` (Nucifraga REQ-2.12, REQ-2.13, REQ-2.14, #1017); **Integral review** (F40), the last minor version before 2.0, in seven areas, one issue each (WF-4.1): (1) **lineage**, with a semantic hash of each model element and a `compare` of two models by meaning (Nucifraga REQ-2.2, #1017): a transformation kind for every physical input, mapped onto the OpenLineage column-lineage transformation types, and an impact query over the model dependencies (#922); (2) **security**: an independent review of filters, parameters, contracts, the MCP server and the supply chain against the threat model, with fuzzing of every public input (#923); (3) **correctness and quality**: differential execution on DuckDB and ClickHouse, every behavioral rule covered or exempted with a reason, raised mutation and coverage floors (#924); (4) **speed and scalability**: section 5.6 measured on large generated models, quadratic paths removed, memory measured (#925); (5) **maintainability**: code and specification against the engineering standards, a contributor guide that lets a new maintainer build, test and release without the original author, and the specification restructuring and re-audit (#926, #816); (6) **contracts for the neighbors**: what the interface (Ceyx, through Accipiter) and the storage need from the compiled plan, lineage, explanation, description and errors (#927), including an explanation of a compiled question written for its audience (Nucifraga REQ-2.6, #1017); (7) **Apache Ossie 100%**: no expected failure left in the Ossie suites, every declared deviation removed or justified again, the Ossie mapping complete, every extension with an Ossie equivalent deprecated, full conformance claimed (OSS-2.5), and a comparison with the other published Ossie implementations (#930) |
| 1.11.0 | Tentative | **Listings and one-to-one** (F4, F10; prerequisites of the ontology, decision 0008): row listings without aggregation, and one-to-one relationships traversed in both directions; from Nucifraga (#1017), tentative: query parameters, phase 1 (F41, REQ-2.4), a metric tree (REQ-2.10), and goals as targets with temporal validity (VAL, REQ-2.11); and, only if the maintainer approves it by name (P10), the permissions document (PRM, #1092, #1093, #1094; Ceyx and Accipiter), an extension moved from 1.9.0 on 2027-01-01 because Apache Ossie defines no permissions |
| 1.12.0 | Tentative | **One-to-many paths** (F9; prerequisite of the ontology): one-to-many paths and bridge datasets, without double counting |
| 1.13.0 | Tentative | **Ontology, phase 1** (F23, experimental, decision 0008): load, validate and describe an Apache Ossie ontology and its mapping, filtered by permission; its dependencies and diff. Starts under the conditions of decision 0008; its specification (phase 0) may be written earlier |
| 1.14.0 | Tentative | **Ontology, phase 2** (F23, experimental): compile and explain ontology queries for concept populations and links, lowered to `menura.query` |
| 1.15.0 | Tentative | **Ontology, phase 3** (F23, experimental): check queries for `requires` constraints and multiplicities; non-recursive derivations once Apache Ossie defines their expressions. Phase 4, the normative switch and the end of the experimental mark, follows the official Apache Ossie release of the ontology |
| 1.x | — | Native adoption of each new official Apache Ossie capability; matching extensions deprecated |
| 2.0.0 | — | **A clean major version**: no backward compatibility with 1.x remains. **Removals** (#1134; 7.2a rule 8, CON-6.1a), each with all its code: the former name `semantic_compiler` in contract names (`WCAT-05`, `WQRY-01`) and as extension namespace (`W0C-02`), its `migrate` rewrite (MIG-3.2a) and the binary alias `semantic-compiler` (CON-0.5); the query member `filter` (`WQRY-02`, QRY-3.5); an expression compiled from a lone `ANSI_SQL` entry (`W0B-04`, DEV-12); `vendor_name: COMMON` in the development line and in queries (`W0C-03`, `WQRY-03`, MDL-2.6); and every form a later 1.x deprecates, added to this row by the same pull request that deprecates it |

Modules outside the compiler (executor, natural-language translator, gateway, pipelines) have
their own roadmaps in their own repositories.

Each item planned for a later version gets its specification when that version opens, and
none of them breaks a contract: they add optional fields, extensions and catalog entries only
(section 3.3).

## 7.2a Release policy

Every version after the MVP follows these rules. Each one names who acts: the specification
session plans, the maintainer tags.

1. **Theme first.** Each minor version (X.Y.0) has one theme, planned in 7.2 before work
   starts: a coherent set of features that a user adopts together.
2. **Target date and cycle.** A minor version lasts at most five days in total: four days of
   implementation, then one day of freeze, every day including weekends (the platform's cycle,
   ornis decision 48, adopted on #850 from 1.6.0). Its target date in 7.2 is the fifth day. The
   dates of later rows are upper bounds: each version opens when the previous one ships, and
   its row gets its five-day date then. On the target date the version
   ships with what is complete; any unfinished item moves to the next version. The date moves
   only for a defect that would make the release unsafe. When every item planned for the
   version is complete and tested before the target date, the version may ship early.
3. **Release only complete items.** An item ships only when it is merged, tested and
   documented. A single feature never justifies a release by itself.
4. **Accumulate on `main`.** Between releases, finished work stays on `main` unreleased.
   Unfinished items are never shipped half-done.
5. **Freeze.** On the last day of the cycle (rule 2), only fixes are merged: no new feature,
   contract field or rule.
6. **Patches are for fixes only.** A patch version (X.Y.Z) corrects a bug, a security issue,
   or an engine or dependency pin that another project needs. It never adds a feature, a
   contract field or a rule. It is tagged from `main` when `main` holds no unreleased feature;
   otherwise the fix ships in the next minor version.
7. **No maintenance branches.** Only the latest version is supported. A fix that cannot wait
   for the target date is shipped by tagging the next minor version early from `main`, which
   only ever holds complete items (rules 3 and 4).
8. **Only major versions remove.** A major version (X.0.0) is the only place for a removal or
   any other breaking change, announced in 7.2 at least one minor version ahead. Until then the
   replaced form keeps working with its warning: what 1.4 replaces works in every 1.x and is
   deleted in 2.0.0, with all its code (P11, CON-6.1a). Up to and including
   1.0.0 the rule of the platform is the opposite, no backward compatibility and no exception.
   Menura passed 1.0.0, so in Menura that rule governs only contracts at `0.x` (CON-6.1b,
   decision 0010).
9. **Cross-project needs.** A request from another project goes into the next planned release
   of its kind (patch or minor), not into a release of its own, unless it blocks that
   project's production use.
10. **Release notes.** Every release publishes notes written for its users: what was added,
    changed, fixed, deprecated and removed, with the contract versions it produces and accepts.
    Every changed, deprecated or removed form is shown with how it is written now.
11. **Plan, then tag.** Before tagging, the row of the version in 7.2 lists exactly what
    shipped; anything moved out is listed in a later row, never dropped.
12. **Nothing pending at the tag.** Before the maintainer tags, the specification session checks,
    and lists in the release pull request: every job on the last commit of `main` passed,
    including the last run of every scheduled workflow of CI-2 (a scheduled failure is a defect
    of the version, fixed before the tag); no open issue names the version, and no
    `spec-defect` or watch issue (`ossie-watch`, CI-3.3, `dependency-watch`) is open without a
    written reason; the neighbors are read again (WF-10.3); and the compatibility capture of the
    previous version exists (CS-6.1). A patch exists for what this check could not see, never
    for what it skipped.

## 7.2b Neighbors

Each version of Menura names the exact version of each neighbor it needs. The specification
session reads a neighbor's version only from what the neighbor has published (a tag or a
release), never from memory. Its findings are kept in the hand-over, `.claude/handoff.md` (WF-11.2).

- **WF-10.1** **Neighbors.** The neighbors of Menura are the projects whose version this specification pins: Apache Ossie (section 4.1), DuckDB (E6-5.4) and ClickHouse (E6-7.10). Modules that consume Menura's contracts (section 3.1) are not neighbors, because Menura depends on none of them (A1, A6).
- **WF-10.2** **Session start.** At the start of every specification session, before any other work, the specification session reads, for every neighbor, its last published version, the notes of that version and its roadmap. It writes in the hand-over (`.claude/handoff.md`), with the date, the last published version of each neighbor and what the next version of Menura needs from it.
- **WF-10.3** **Read again.** The specification session repeats WF-10.2 before it presents the plan of a version, before a version ships (7.2a rule 11), and when an automatic watch, such as the Apache Ossie watch (OSS-4.1), reports a change of a neighbor.
- **WF-10.4** **First line of a plan.** The first line of every version's plan, in the issue that opens the version and in its row of 7.2 once the plan is presented, names for each neighbor the version it needs and whether that version is published today, for example: "Needs Apache Ossie 0.3.0 (not published), DuckDB 2.0.1 (published), ClickHouse 26.3 LTS (published)".
- **WF-10.5** **Tell the maintainer.** When a neighbor's published version answers something Menura asked for, or changes what a planned version needs, the specification session tells the maintainer at once, with the effect on the plan and a recommendation.
- **WF-10.6** **Request issue.** The platform installer `ornis` asks Menura for what it needs through one request issue in this repository, #850. At every specification session start, the specification session reads every comment of #850 and answers there.
- **WF-10.7** **Dependency board.** At every specification session start, the specification session reads the dependency board of the platform, eribertocz/ornis#28. For every yellow or red row where Menura is the module others wait for, it acts: it delivers, or it answers on #850 with a new promised version and date. It tells the maintainer in both cases.
- **WF-10.8** **Needs from other modules.** What Menura needs from other modules of the platform is kept in the table below, with the module version, what is needed, the Menura version and date that need it, and what the other module promised, with its source. `ornis` copies its board from this table. A neighbor's version (WF-10.1) is never written from memory.
- **WF-10.9** **Promises changed.** When a Menura version or date that Menura promised to another module changes, the specification session says it on #850 the same day.

| Needs | From | What | Needed by | Promised | Source |
|---|---|---|---|---|---|
| Menura 1.6.0 | `ornis` 0.1.0 | `ornis-delivery` published, to run the delivery check in Menura's release workflow (C6, DLV-14.8) | 2026-12-25 (target of 1.6.0) | 0.1.0 on 2026-12-23 | #850 |
| Menura 1.9.0 | `ornis` 0.2.3 | C6 1.1 published (DLV-1.11) and an `ornis-delivery` that reads it, to check the sheet that declares it (CI-5.5, CI-5.8) | 2027-01-07 (target of 1.9.0) | Delivered: C6 1.1 on `main` on 2026-12-27, `ornis-delivery` 0.2.3 published the same day | #850 |

What Menura has offered to other modules, kept here so that a change is reported the same day (WF-10.9):

| Offered to | What | Menura version | Date | State | Source |
|---|---|---|---|---|---|
| `ornis` | An installable program under C6 1.0, kind `tool` | 1.6.0 | 2026-12-25 (target) | Proposed; final when the maintainer approves #775 | #850 |
| `accipiter` | `filter_terms` in the compiled plan, for audit masking (PLN-9) | 1.6.0 | On `main` by 2026-12-23; released 2026-12-25 (target) | Accepted by the maintainer on 2026-12-20 | #863 |
| `ornis` | `delivery_contract` `1.1` in the release sheet, which `ornis` 0.3.0 requires | 1.9.0 | 2027-01-07 (target; moved from 2026-12-31) | Accepted by the maintainer on 2026-12-28 | #850 |

## 7.3 Capability scope

| Capability | How it is provided | When |
|---|---|---|
| Query filters, row-level field expressions, basic aggregates | Apache Ossie | MVP |
| Metrics built from metrics | Derived extension | MVP |
| Balances and other semi-additive metrics | Additivity and population extensions | MVP |
| Time grain and date range | Query extension | MVP |
| Choosing between relationships (role-playing dates) | Query `paths` | MVP |
| Dataset, field and row security | Security extension | MVP |
| Precomputed summaries | Summaries extension | MVP |
| Period to date, prior period, share of total | Context extension | MVP |
| Standard calendar | Time fields of the model | MVP |
| Fiscal and custom calendars | Calendar extension: explicit field mapping | After |
| Moving windows, running totals | Window extension (deferred by Apache Ossie) | After |
| Ranking and top N per group | Query extension (`rankings`, ranking extension) | After |
| Metric templates applied to many metrics | Template extension | After |
| Query parameters | Query extension | After |
| Display formats | Metadata passed through to hosts | After |
| Relationships declared by the query | Query extension | After |
| Calculations over a displayed result | Host responsibility | Never in the compiler |
| Forecasting and anomaly detection | Host responsibility: Menura compiles deterministic SQL, and forecasting needs statistical models; a consumer can flag the points outside the limits of a fitted trend (F37) | Never in the compiler |

## 7.4 Backlog after the MVP

| ID | Item |
|---|---|
| F1 | Moving windows and running totals (window extension, 1.5.0); ranking and top N per group (ranking extension, 1.5.0); in the SQL form, with F28 |
| F2 | Predicates on metric values (`HAVING`) |
| F3 | Subtotals (`ROLLUP`, `CUBE`, `GROUPING SETS`), with subtotals of several levels in one request (1.8.0) |
| F4 | Tentatively 1.11.0: row listings without aggregation; a prerequisite of F23 (decision 0008) |
| F5 | Per-metric filters and filter exemptions |
| F6 | Window functions in model expressions, when Apache Ossie defines them |
| F7 | Aggregates whose arguments read several datasets |
| F8 | Nested aggregates |
| F9 | Tentatively 1.12.0: one-to-many paths and bridge datasets; a prerequisite of F23 (decision 0008) |
| F10 | Tentatively 1.11.0: traversing one-to-one relationships in both directions; a prerequisite of F23 (decision 0008) |
| F11 | Several fields in a semi-additive `over` |
| F12 | Path choice declared inside a metric |
| F13 | Custom calendars (for example 4-4-5) and custom grains |
| F14 | Date formatting functions |
| F15 | Summaries for semi-additive metrics, once their full semantics is proven preserved |
| F16 | Combining a summary with recent base rows |
| F17 | Approximate, re-aggregable distinct counts |
| F18 | Recomposing `STDDEV` and `VAR` from components |
| F19 | Value masking |
| F20 | Normative reader for the next official Apache Ossie release, with migration |
| F21 | Done for the development line: dataset-scoped metrics (QRY-3.2), and `AGG(dataset.metric)` in derived metrics from 0.4.0 (DER-2.2, DER-5.1.2) |
| F22 | Project-specific `vendor_name` replacing `COMMON` + `namespace` |
| F23 | Tentatively 1.13.0 to 1.15.0 (phases 1–3), experimental: Apache Ossie Layer 4 (ontology), in an `ontology` crate behind a Cargo feature off by default, with experimental contracts and no change to a contract frozen at 1.0.0. It starts when the maintainer declares the minimum work of the BI application and of the AI layer done; implementation also needs an official Apache Ossie release (or release candidate) with the ontology structure and mapping documents, and F4, F9 and F10 released (decision 0008) |
| F24 | Done: the project is named Menura (`menura`); the former name is accepted through major version 1 of the contracts (CON-0.5) |
| F26 | Natural-language translator module (separate repository) |
| F27 | Filling time gaps with an explicit time spine |
| F28 | Layer 2 SQL growth, grouped by theme (1.6.0 joins, SQJ; 1.8.0 completion, 7.2), each construct with its suite cases: `HAVING`, CTEs and subqueries, `USING` and `NATURAL` joins, relations separated by commas, parenthesized joins, `LATERAL`, set operators, ranking window functions over `AGG` terms lowered to `Rank` (RNK-1.3), until full Layer 2 conformance |
| F29 | Scheduled for 0.9.0: `menura-mcp` (ARC-6.1, ARC-6.2, decision 0007) |
| F30 | An in-toto Statement v1 export of the audit record (PLN-6) and the plan, built by an external adapter, never by the core (after 0.7.0) |
| F31 | A limited Kani pilot on small pure functions, with stated properties and limits; never presented as a global proof |
| F32 | A `wasm32` build profile study, never required |
| F33 | Scheduled for 0.8.0: `menura diff`, a pure CLI command that classifies changes to metrics and fields between two models (added, changed, removed) from the per-definition hashes and `migrate` (E0H-3), with the model-dependency contract (decision 0007) |
| F34 | Context modifiers (`prior_period`, `period_to_date`) in the typed query, after 1.0.0; until then they are model metrics (CTX) |
| F35 | Unscheduled (moved out of 1.7.0 on 2026-12-22, Apache Ossie first): planned only when a neighbor needs it and Apache Ossie offers no form, expressed in standard Apache Ossie where it can be; an "Other" group for ranked top N, which combines the rows beyond N into one row |
| F36 | Unscheduled (moved out of 1.7.0 on 2026-12-22, Apache Ossie first): planned only when a neighbor needs it and Apache Ossie offers no form, expressed in standard Apache Ossie where it can be; bins, a model field that groups a number field into equal-width bins and gives each bin its lower and upper limits (histograms) |
| F37 | Unscheduled (moved out of 1.7.0 on 2026-12-22, Apache Ossie first): planned only when a neighbor needs it and Apache Ossie offers no form, expressed in standard Apache Ossie where it can be; a fitted linear trend of a series with its two limits, computed in SQL and named as a fitted trend in the catalog |
| F38 | Unscheduled (moved out of 1.7.0 on 2026-12-22, Apache Ossie first): planned only when a neighbor needs it and Apache Ossie offers no form, expressed in standard Apache Ossie where it can be; a percentile family, a catalog mark that groups the lowest value, lower quartile, median, upper quartile and highest value of one base metric (box plots), built on the existing percentile functions |
| F39 | In 1.10.0 only if the maintainer approves it by name (P10): financial statements, statement rows defined by the model over members, as sums, differences and ratios of named rows (profit and loss) |
| F40 | Scheduled for 1.10.0: an integral review in seven areas (lineage, security, correctness, speed and scalability, maintainability, contracts for the neighbors, Apache Ossie 100%), with its findings fixed in that version or planned in a later one |
| F41 | Tentative for 1.11.0: query parameters, phase 1 (Nucifraga REQ-2.4, #1017): named, typed values a query supplies and the model references, bound as parameters, never concatenated into SQL |

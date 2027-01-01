# Apache Ossie mapping

One row per Apache Ossie rule, with the rule of this specification that implements it and the
conformance cases that cover it (OSS-4.5). Rows are added by the issues that implement them.

| Apache Ossie release | Section | Rule | Specification rule | Conformance cases |
|---|---|---|---|---|
| 0.1.1 | Schema | Document structure | E0B-2, E0B-3 | — |
| dev (tracked) | Layer 3 §3 | Query parts and validation | QRY-3, E1-3 | — |
| dev (tracked) | Layer 3 §3.4, §3.7 | `filters`, at most one entry; an empty list is no filter | QRY-3.4, QRY-3.5, E1-3.4 | — |
| dev (tracked) | Layer 3 §3.8 | SQL and JSON result bindings; equal names in the SQL binding, `E_NAME_COLLISION` in the JSON binding | QRY-8, E6-4.16, E6-7.17, EXE-3.5 | — |
| dev (tracked) | Layer 3 §8 | Error order | E2-5 | — |
| dev (tracked) | Layer 3 §4, §5.3 | Paths and reachability | E3-3 | — |
| dev (tracked) | Layer 3 §5.4–5.5 | Branches and stitching | E4-4, E4-5 | — |
| dev (tracked) | Layer 3 §5.6 | Dimension-only queries | E3-5 | — |
| dev (tracked) | Layer 3 §9, Appendix A.1 | An engine MAY answer sorting, limits and result-level window functions only on an explicit request | QRY-4, RNK-1, OSS-2.6 | — |
| dev (tracked) | Layer 2 §6 | `AGG()` | E1-4, SQJ | — |
| dev (tracked) | Layer 2 §7.6 | Joins of any type and condition; joining on a measure is an error | SQJ-2, SQJ-3.3, SQJ-5.3 | — |
| dev (tracked) | Layer 2 §8.1, §8.3 | Input sets, no fan-out, no chasm trap | SQJ-4.3, SQJ-5.1, SQJ-5.2 | — |
| dev (tracked) | Layer 2 §8.1 | Groups fixed by joins, filters and grouping | SQJ-4.7, SQJ-5.4 | — |
| dev (tracked) | Layer 2 §7.4 | `GROUP BY`, `GROUPING SETS`, `CUBE`, `ROLLUP` range over fields; the grouping sets the level of each measure; `GROUP BY ALL` skips measures | SQG-1.2, SQG-2, SQG-2.6 (from 1.8.0) | — |
| dev (tracked) | Layer 2 §7.6 (not named) | `USING`, relations separated by commas, parenthesized joins; `NATURAL` and `LATERAL` | SQJ-2.9 to SQJ-2.11 (from 1.8.0); `NATURAL` from 1.9.0 (SQN-2.9); SQJ-2.13 keeps `EQRY-05` for `LATERAL` | — |
| dev (tracked) | Layer 3 appendix A.1 | Grouping sets are a possible future option of Layer 3; `GROUPING()` tells subtotals from NULL groups | SQG-1.1 (the wide-table form has none), SQG-3.1 | — |
| dev (tracked) | Layer 2 §7.1, §7.7 | Measures pass unchanged through unaggregated selects, derived tables, scalar subqueries and CTEs | SQN-1.4, SQN-3.2, SQN-3.3 | `sqn-cte-001`, `sqn-cte-002`, `sqn-measure-002` |
| dev (tracked) | Layer 2 §7.2, §7.5 | Aggregated selects, `HAVING` and `ORDER BY` over `AGG()` and ordinary aggregates | SQN-4.1 to SQN-4.3, SQN-4.9 | `sqn-having-001`, `sqn-having-002`, `sqn-raw-001` |
| dev (tracked) | Layer 2 §7.3 | `AGG()` in a scalar subquery of `WHERE` | SQN-2.5, SQN-2.6, SQN-4.8 | `sqn-scalar-001`, `sqn-scalar-002`, `sqn-scalar-007` |
| dev (tracked) | Layer 2 §7.8 | Set operators and `DISTINCT` rejected over unevaluated measures, valid over values | SQN-5 | `sqn-set-001`, `sqn-measure-003` |
| dev (tracked) | Layer 2 §13.1 | Returning an unevaluated measure at the top level is left to the engine | SQN-3.4 | `sqn-measure-001` |
| dev (tracked) | Expression language, window functions | Ranking, offset and aggregate window functions, the listed frames, NULL placement | SQN-6 | `sqn-window-001` to `sqn-window-004` |
| dev (tracked) | Layer 2 §11.3 | Relationships are informational: the tool writes the join from the predicate and chooses its type | SQJ-1.2, SQJ-4.2 | — |
| dev (tracked) | Layer 2 §5 | `METRIC()` defines a measure in a query (replaces `TO MEASURE`) | E1-4 (outside the version 1 subset: `EQRY-05`) | — |
| dev (tracked) | Core §Datasets | A key names each field once; unquoted names compare case-insensitively, so `[email, EMAIL]` is invalid | E0D-3.1, DEV-2 (`E0D-01`) | — |
| dev (tracked) | Core §Datasets | A `unique_keys` definition that restates another is reported as a warning | E0D-3.1 (`W0D-02`; Menura also reports one that restates `primary_key`) | — |
| dev (tracked) | Core §Metric Scoping, rules 7–9; Expression language §Measure Evaluation: `AGG` | A dataset-scoped metric may call `AGG(source.measure)` only when its `source` is a measure relation; a consumer that generates SQL rejects any other `AGG` | E0F-2.2, section 4.5 (`E0F-02`: a catalog `source` is never a measure relation) | — |
| dev (tracked) | Expression language §Metric Definition: `METRIC` (RESERVED) | `OSSIE_SQL_2026` expressions MUST NOT call `METRIC`, in any capitalization | E0F-2.6 (`E0F-02`) | — |
| dev (tracked) | Compliance suites (`compliance/query/README.md`, `compliance/wide_table/README.md`) | Each case is an `ost` script; the query and the expected table or error code are normative, the expansion is not; comparison rules | CS-4.4, CS-4.6, OSS-2.4 | — |
| dev (tracked) | Core §Expression Object | `expression.dialects` is renamed `nonportable_dialects`; the old key is not accepted | Section 4.5, OSS-5.1 | — |
| dev (tracked) | Core §Cardinality; Layer 3 §4 | A relationship may declare `ManyToOne` (default), `OneToMany` or `OneToOne`; a step crosses it in each direction its cardinality allows | OSS-5.3, E0E-3.2, E3-3.1 | `wide_table/a22_step_from_to_side`, `wide_table/e26_no_step_from_one_side` |
| dev (tracked) | Core §Extended Metadata | `display_name` and `extended_metadata` never change query results | OSS-5.4 | — |
| dev (tracked) | Expression language §Date parts | `DAYOFWEEK` is the ISO 8601 day number, Monday 1 to Sunday 7 | E0F-10 (date parts) | `query/dayofweek_iso` |
| dev (tracked) | Core §Source; schema `Source`, `TableSource` | A `source` is a string or an object with a `kind`; `kind: table` names one table or view by its `identifier` parts; a consumer rejects a kind it does not support | OSS-5.5, OSS-5.6, OSS-5.7, CAT-4, E6-4.3 (DEV-11 removed in 1.7.0) | planned in #920 |
| dev (tracked) | Expression language §Pattern Matching: `REGEXP_LIKE` (REQUIRED) | Regular expression match; syntax and anchoring not fixed by Ossie | E0F-12 (Menura's reading: RE2, partial match), E6-5.8, E6-7.18 | planned in #920 |
| dev (tracked) | Expression language §Date/Time Extraction: `MILLISECOND` (REQUIRED) | A date part of `EXTRACT` and `DATE_PART` | DEV-10 (outside the subset until Ossie fixes whether it includes the seconds) | — |
| dev (tracked) | Core §Expression Object (#868) | An entry of `nonportable_dialects`, `ANSI_SQL` included, never stands in for the top-level `sql` | DEV-12 | — |
| dev (tracked) | Compliance `compliance/portability` (M0–M8) | Fixtures and outcome vocabulary for model portability | OSS-2.7, OSS-2.7a, OSS-2.7b (through `migrate` and `describe`) | implemented in 1.7.0 (#920) |
| dev (tracked) | `extensions/` (registry, not normative) | Dialect and vendor tokens, function mappings, NULL placement by engine | OSS-4.9, OSS-4.9a | — |

## Inventory of `apache/ossie` (OSS-4.8)

Read at `f756246ede24a68e780c164a0bbe7af6b4b8633c` (2026-12-26); latest release tag `osi-0.1.1-rc1`. Core specification on that commit: `0.3.0.dev0` (draft). Since `438b953`: `compliance/wide_table/` (README, `a34`, `e34`, the retail keys model) and 13 lines of `compliance/expressions/invalid.txt` (vendored; two of them needed the E0F-9.1 code `E0F-01` for an unclosed `CAST`, #1108); `ontology/ontology.md` states that `derived_by` entries combine by union and `requires` entries by conjunction (#1207, recorded for the Layer 4 design); `python/` and the portability grader are Ossie tooling, not vendored. `core-spec/ossie-schema.json`, `compliance/query/` and the vendored portability files are byte-identical. No registry difference with E6 (OSS-4.9a).

Read again at `409d704ec12ab7033cb91907fe27ec0243ca7e87` (2026-12-31), to plan 1.9.0; #1131 moves the tracked commit. No specification document of `core-spec/` or `ontology/` changed since `f756246`; the changes are new cases of `compliance/query/`, `compliance/wide_table/` and `compliance/expressions/`, the grammar tests, and Ossie's own tooling (`validation/`, `ost/`, `python/`). Against the query, wide-table and portability suites of that commit, Menura 1.8.0 passes 226 of 236 cases; the other 10 are in 1.9.0 (roadmap 7.2). Apache Ossie still defines no ontology query and no permissions.

| Directory or document | Status | Rule, reason or plan |
|---|---|---|
| `core-spec/spec.md`, `ossie-schema.json`, `spec.yaml`, `extended_metadata.md` | Implemented, with deviations | Layer 1, section 4.1 and the rows above; the object `source` in 1.7.0 (OSS-5.6, #920); DEV-12 |
| `core-spec/expression_language.md`, `grammar/` | Implemented, with deviations | E0F; `REGEXP_LIKE` in 1.7.0 (E0F-12, #920); DEV-10 (`MILLISECOND`); `TRY_CAST` (RECOMMENDED) from 1.9.0 (E0F-11.3); the other RECOMMENDED and the EXPERIMENTAL functions are outside the subset (E0F-2.6) |
| `core-spec/relational_semantics.md` | Partly implemented | Layer 2: SQJ; SQN (nested queries) and the rest in 1.8.0 (F28) |
| `core-spec/wide_table_semantics.md` | Implemented except `filters` | Layer 3; `filters` in 1.7.0 (#809) |
| `core-spec/spec_layers.md` | Not applicable | Informational overview |
| `compliance/query`, `compliance/wide_table`, `compliance/expressions` | Implemented | Vendored suites (OSS-2.3, OSS-2.4, E0F-9.1); the new scripts `date_time_construction`, `integer_true_division` and `min_max`, and the unskipped `a16`, `a19`, `a20` and `a21`, are vendored with the tracked commit (#920) |
| `compliance/portability` | Implemented | 1.7.0 (#920): OSS-2.7 to OSS-2.7b |
| `extensions/README.md`, `dialects/`, `function_mappings.md`, `vendors.md`, `nonportable_dialects.md`, `nonportable_extensions.md` | Implemented as a registry | OSS-4.9, OSS-4.9a: not normative; the E6 rules agree with its DuckDB and ClickHouse entries. Difference: Menura's extensions use `vendor_name: COMMON` (MDL-2), which the registry does not list and which it describes as no shared token |
| `ontology/` | Planned | Layer 4, 1.13.0 to 1.15.0, decision 0008, after an official release; `ontology/ontology.md` changed at `f756246` (#1207: `derived_by` by union, `requires` by conjunction), recorded for that design |
| `rest/openapi.yaml` | Not applicable | Served by Accipiter (Accipiter decision 0122); Menura gives the validation it needs (#935) |
| `validation/` | Not applicable | Ossie's reference validator; Menura compares against it (OSS-2.1) |
| `bi-sql-examples/`, `examples/`, `docs/` | Not applicable | Informational |
| `ost/`, `python/`, `scripts/`, `dev/`, `Makefile` | Not applicable | Ossie's own tooling; `ost` scripts are read through the suites (CS-4.4) |
| `README.md`, `CONTRIBUTING.md`, `DISCLAIMER`, `LICENSE`, `NOTICE` | Not applicable | Project documents; `LICENSE` and `NOTICE` are vendored with the suites |
| `ROADMAP.md` | Not applicable | Read at every update to plan extensions in the form Ossie is most likely to adopt (OSS-3.1) |

# Apache Ossie mapping

One row per Apache Ossie rule, with the rule of this specification that implements it and the
conformance cases that cover it (OSS-4.5). Rows are added by the issues that implement them.

| Apache Ossie release | Section | Rule | Specification rule | Conformance cases |
|---|---|---|---|---|
| 0.1.1 | Schema | Document structure | E0B-2, E0B-3 | — |
| dev (tracked) | Layer 3 §3 | Query parts and validation | QRY-3, E1-3 | — |
| dev (tracked) | Layer 3 §4, §5.3 | Paths and reachability | E3-3 | — |
| dev (tracked) | Layer 3 §5.4–5.5 | Branches and stitching | E4-4, E4-5 | — |
| dev (tracked) | Layer 3 §5.6 | Dimension-only queries | E3-5 | — |
| dev (tracked) | Layer 3 §9, Appendix A.1 | An engine MAY answer sorting, limits and result-level window functions only on an explicit request | QRY-4, RNK-1, OSS-2.6 | — |
| dev (tracked) | Layer 2 §6 | `AGG()` | E1-4, SQJ | — |
| dev (tracked) | Layer 2 §7.6 | Joins of any type and condition; joining on a measure is an error | SQJ-2, SQJ-3.3, SQJ-5.3 | — |
| dev (tracked) | Layer 2 §8.1, §8.3 | Input sets, no fan-out, no chasm trap | SQJ-4.3, SQJ-5.1, SQJ-5.2 | — |
| dev (tracked) | Layer 2 §8.1 | Groups fixed by joins, filters and grouping | SQJ-4.7, SQJ-5.4 | — |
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

## Inventory of `apache/ossie` (OSS-4.8)

Read at `ac32edbe3ba1a3c888a22d1eb8a8268a85307860` (2026-12-21); latest release tag `osi-0.1.1-rc1`. Core specification and ontology on that commit: `0.3.0.dev0` (draft).

| Directory or document | Status | Rule, reason or plan |
|---|---|---|
| `core-spec/spec.md`, `ossie-schema.json`, `spec.yaml`, `extended_metadata.md` | Implemented | Layer 1, section 4.1 and the rows above |
| `core-spec/expression_language.md`, `grammar/` | Implemented, with deviations | E0F; DEV-10; the RECOMMENDED and EXPERIMENTAL functions are outside the subset (E0F-2.6) |
| `core-spec/relational_semantics.md` | Partly implemented | Layer 2: SQJ; the rest in 1.8.0 (F28) |
| `core-spec/wide_table_semantics.md` | Implemented except `filters` | Layer 3; `filters` in 1.7.0 (#809) |
| `core-spec/spec_layers.md` | Not applicable | Informational overview |
| `compliance/query`, `compliance/wide_table`, `compliance/expressions` | Implemented | Vendored suites (OSS-2.3, OSS-2.4) |
| `compliance/portability` | Planned | 1.7.0, #920: run the M0–M8 fixtures through `migrate` and `describe` |
| `extensions/dialects`, `function_mappings.md`, `vendors.md`, `nonportable_dialects.md`, `nonportable_extensions.md` | Planned | 1.7.0, #920: follow the dialect and function registry in the generators |
| `ontology/` | Planned | Layer 4, 1.13.0 to 1.15.0, decision 0008, after an official release |
| `rest/openapi.yaml` | Not applicable | Served by Accipiter (Accipiter decision 0122); Menura gives the validation it needs (#935) |
| `validation/` | Not applicable | Ossie's reference validator; Menura compares against it (OSS-2.1) |
| `bi-sql-examples/`, `examples/`, `docs/` | Not applicable | Informational |
| `ost/`, `python/`, `scripts/`, `dev/` | Not applicable | Ossie's own tooling; `ost` scripts are read through the suites (CS-4.4) |
| `ROADMAP.md` | Not applicable | Read at every update to plan extensions in the form Ossie is most likely to adopt (OSS-3.1) |


# Contract: query

**Contract version:** 1.5.0 · **Owner:** `menura` · **Producers:** hosts, gateways, translators · **Consumer:** compiler

## QRY-1 Purpose and Apache Ossie status

A query asks for metrics, grouped by dimensions, under filters. It has two forms:

| Form | Field | Apache Ossie basis |
|---|---|---|
| Wide-table form | `query` | Layer 3 wide-table query interface, JSON binding |
| SQL form | `sql` | Layer 2 relational query interface with `AGG()`, exact semantics, version 1 subset (E1-4) with joins (SQJ) |

- **QRY-1.1** Apache Ossie 0.1.1 defines the semantic model only. Layers 2 and 3 are normative at the tracked development commit (OSS-1.1).
- **QRY-1.2** Merged into OSS-2.5 in 1.8.0; kept so that references resolve.

## QRY-2 Envelope

| Field | Required | Rule |
|---|---|---|
| `contract` | Yes | `menura.query` |
| `contract_version` | Yes | Semantic version, accepted as in CAT-3.2 |
| `time_zone` | Yes | IANA time zone name |
| `reference_time` | If the query needs "now": a relative `date_range`; a filter that uses `CURRENT_DATE`, `CURRENT_TIME` or `CURRENT_TIMESTAMP`; a metric or dimension whose model expression uses one of them, directly or through the fields and metrics it reads; or an applicable row policy (E4-6.9) that uses one (otherwise `EQRY-03`, located at the first such `date_range`, filter, metric or dimension in query order, E2 row 12b; when only a row policy needs it, located at `/query` by E4, and its message never names the policy, SCY-4a.1) | RFC 3339 instant with offset. The compiler never reads a clock (P2). It keeps microseconds: further fraction digits are truncated toward the earlier instant, and a leap second (`:60`) reads as `:59.999999` of the same minute, so neither moves the instant across a unit of QRY-4.2. A year outside 0001–9999, as written or after conversion to UTC, is `E_INVALID_QUERY` at `/reference_time`, checked with the JSON Schema. |
| `query` or `sql` | Exactly one | The question |

Envelope checks run before schema validation, in the order of E1-2.1.

## QRY-3 Wide-table form

The portable part is exactly the Apache Ossie Layer 3 JSON query representation
(`core-spec/wide_table_semantics.md` section 3.7): `dimensions`, `metrics`, `filters`.

- **QRY-3.1** At least one dimension or metric (`E_EMPTY_AGGREGATION_QUERY`). `null` values and unknown keys are `E_INVALID_QUERY`.
- **QRY-3.2** References. A field is `dataset.field`. A model metric (every metric of a 0.1.1 model) is referenced by its bare name `metric`. A dataset metric (development-line models only) is `dataset.metric`.
- **QRY-3.3** All other Layer 3 rules apply as specified in stages E1–E4.
- **QRY-3.4** **Filters.** `filters` is a list of filter texts (Layer 3 section 3.4). An empty list is the same as a query without `filters`. A list of two or more entries is `E_DEFERRED_MULTIPLE_FILTERS`, located at its second entry (`/query/filters/1`), at E2-5 row 1a. **The query filter** is the one entry of `filters`, when there is one; it must read one dataset (`E_CROSS_DATASET_FILTER`), as Layer 3 section 3.4 states. The compiler never splits a filter into its conjuncts: `orders.amount > 20 AND customers.region IS NULL` is `E_CROSS_DATASET_FILTER`, and the same predicate is expressed, non-portably, by two entries of the extension `filters` (QRY-4.4).
- **QRY-3.5** **Deprecated `filter`.** The member `filter` of contract versions up to 1.3.0, one filter text, stays accepted until 2.0.0 (CON-6.1) and is read exactly as `filters` with that one entry. It reports `WQRY-02`, with `removal` `"2.0.0"` (CON-6.2), located at `/query/filter`, under the conditions of E1-2.4, after every `WQRY-01` and `WQRY-03`. A query with both `filter` and `filters`, whatever their contents, is `E_INVALID_QUERY`, located at `/query/filter`, reported at E2-5 row 1 right after the JSON Schema (E1-3.4).

## QRY-4 Extensions

Capabilities Layer 3 lists as future options go in `nonportable_extensions`, one entry with
`vendor_name: MENURA` and `data` an object in the shape of MDL-2: `{"namespace": "menura", "version": 1, …}`. An entry with `vendor_name: COMMON` is the deprecated form (MDL-2.6, `WQRY-03`).
Each is temporary (section 4.3). Another `namespace` is `E_INVALID_QUERY`; a deployment that configures another namespace (MDL-2.3) publishes its own schema with that value.

| Key | Rule |
|---|---|
| `time_grains` | **QRY-4.1** `[{dimension, grain}]`. The dimension MUST be in `dimensions`, at most one grain per dimension, and its field MUST be a time field (`EQRY-09`, `E2-01`). Grains: `day`, `week` (ISO, starting Monday), `month`, `quarter`, `year`, truncated in `time_zone`. |
| `date_range` | **QRY-4.2** `{dimension, from, to}` or `{dimension, relative: {unit, count, include_current}}`. The dimension need not be in `dimensions`. **Absolute:** `from` ≤ `to` (`EQRY-11`), both inclusive dates; for a `date` field the predicate is `from ≤ x ≤ to`; for a `timestamp with time zone` field it is `x ≥ from 00:00` and `x < (to + 1 day) 00:00`, both in `time_zone`, where the upper bound is omitted when `to` is `9999-12-31` (the last date the compiler represents, QRY-2); for a `timestamp` without time zone the same bounds are compared as wall-clock values, without conversion. **Relative:** `count` ≥ 1; a range that reaches outside the years 0001–9999 is `E_INVALID_QUERY`, located at the `date_range` (E2-5 row 12b); the current unit is the unit containing `reference_time` in `time_zone`; with `include_current: true` (default) the range is the `count` units ending with the current unit, otherwise the `count` units ending with the previous unit; it is then an absolute range of whole units. |
| `paths` | **QRY-4.3** `[{from, to, relationships}]`: the relationships, in order, form a path from dataset `from` to dataset `to` (`EQRY-12` otherwise): each step continues from the dataset the previous step reached and crosses its relationship from the relationship's `from` to its `to`, the many-to-one direction (E3-3.1). A step against that direction, a sequence that repeats a dataset, or a step that names a self-relationship is `EQRY-12` (E2-5 row 12b), located at the entry. The path is used whenever the lowering joins `to` from `from`. An entry governs only its pair (`from`, `to`), never another pair whose paths pass through `to` (E3-3.2). Each query element is bound to the join instance at the end of its own path, so the same dataset reached by two different step sequences is two instances (role-playing, E3-4.2a). At most one entry per (`from`, `to`) (`EQRY-12`). |
| `filters` | **QRY-4.4** Additional filters, each following the rules of the query filter (QRY-3.4), combined with AND with each other and with the query filter. They are an explicit request (OSS-2.6): `E_DEFERRED_MULTIPLE_FILTERS` counts only the entries of the query's own `filters` (QRY-3.4), never these. |
| `order_by` | **QRY-4.5** `[{output, direction, nulls}]`; `output` MUST be an output name of the query, a rank output (RNK-3.4) included (`EQRY-10`). Text is ordered by Unicode code point (binary collation, the DuckDB default); E6 never adds another collation. |
| `limit` | **QRY-4.6** Requires an `order_by` that includes every dimension output (`EQRY-04`). |
| `rankings` | Rank the result rows and keep the first N of each group, as the [ranking extension](../extensions/ranking.md) states (RNK-2 to RNK-4). |
| `grouping_sets` | **QRY-4.7** From contract version 1.5.0 (Menura 1.8.0): subtotals of several levels in one request, `{sets, output}`, as [grouping sets](../stages/sql-grouping.md) SQG-9 states: each set is computed from base rows at its own grain, and the grouping output tells a subtotal from a NULL group. |

Out of version 1: predicates on metric values, row listings, per-metric filters. Subtotals: `grouping_sets` (QRY-4.7), from 1.8.0.

## QRY-5 SQL form

- **QRY-5.1** Each model dataset is exposed as the relation `<model name>.<dataset name>`.
- **QRY-5.2** A metric is exposed on relation `D`, and usable as `AGG(alias.metric)`, if it is a dataset metric of `D` (development-line models), or a model metric whose every component has home dataset `D` (DEV-8). Any other metric is not exposed (`E_NAME_NOT_FOUND`).
- **QRY-5.3** The version 1 subset and its semantics are in E1-4; joins are in the [SQL joins chapter](../stages/sql-joins.md); from 1.8.0, grouping sets are in the [SQL grouping sets chapter](../stages/sql-grouping.md), and nested queries, `HAVING`, set operators and window functions in the [nested queries chapter](../stages/sql-nesting.md).

## QRY-6 Schema and examples

- Schema: [`schemas/query.schema.json`](schemas/query.schema.json)
- Examples: [`examples/query.json-form.example.json`](examples/query.json-form.example.json), [`examples/query.sql-form.example.json`](examples/query.sql-form.example.json)

## QRY-7 Errors

| Code | Condition |
|---|---|
| `E_INVALID_QUERY` | Not JSON, or fails the JSON Schema (Apache Ossie) |
| `E_DEFERRED_MULTIPLE_FILTERS` | Two or more entries in `filters` (Apache Ossie, QRY-3.4) |
| `E_EMPTY_AGGREGATION_QUERY` | No dimensions and no metrics (Apache Ossie) |
| `EQRY-01` | Both or neither of `query` and `sql` |
| `EQRY-02` | Unknown time zone |
| `EQRY-03` | The query needs `reference_time` and has none |
| `EQRY-04` | `limit` without a total `order_by` |
| `EQRY-05` | SQL construct outside the version 1 subset |
| `EQRY-06` | Unsupported extension `version` |
| `EQRY-08` | Unsupported `contract` or `contract_version` |
| `EQRY-09` | `time_grains` on a dimension not in `dimensions`, or two grains for one dimension |
| `EQRY-10` | `order_by`, or a `partition_by` item or `order_by` `output` of a `rankings` entry, names an unknown output, or an output name that two or more outputs have (QRY-8.2) |
| `EQRY-11` | `date_range` with `from` after `to` |
| `EQRY-12` | `paths` relationships that do not chain from `from` to `to`, a step against a relationship's many-to-one direction, a repeated dataset, a self-relationship, or two entries for the same pair |
| `EQRY-13` | SQL item that is not a plain field and has no alias |
| `EQRY-14` | A `rankings` entry partitions by a metric or rank output, or orders by a rank output (RNK-3.2, RNK-3.3) |
| `EQRY-15` | In a SQL query with a join, `AGG(…)` of a semi-additive metric that SQJ-3.6 does not admit, or of a metric that reads one (SQJ-3.4) |
| `EQRY-16` | In a SQL query, an unevaluated measure where it cannot be carried: the result of the top-level query, a joined pass-through relation, a set operator or `DISTINCT` over it, a pass-through block with a window function, `ORDER BY` or `LIMIT` (SQN-3.4) |
| `EQRY-17` | SQL set operator operands with different column counts or incompatible column types (SQN-5.2) |
| `WQRY-01` | Warning: a query or security context uses the former contract name `semantic_compiler.*`, or a query extension uses the former namespace (CON-0.5); read as the new name through major version 1 |
| `WQRY-02` | Warning: a wide-table query uses the deprecated member `filter` (QRY-3.5); read as `filters` until 2.0.0 |
| `WQRY-03` | Warning: the query's extension entry of ours uses the deprecated `vendor_name: COMMON` instead of `MENURA` (MDL-2.6); read as ours until 2.0.0 |
| `E_NAME_COLLISION` | With the JSON result binding, two output names are equal (QRY-8.4); in the SQL form, two output names are equal (E2-5.5); a rank output has the name of another output (RNK-3.4) |
| `E_UNSUPPORTED_QUERY` | The `clickhouse` dialect declines a wide-table query with equal output names (E6-7.17) (Apache Ossie) |

## QRY-8 Result bindings

The compile option `result_binding` (architecture section 3.5) selects the Apache Ossie Layer 3
result binding (`core-spec/wide_table_semantics.md` section 3.8) that the plan's output names
follow: `sql` (section 3.8.1, the default) or `json` (section 3.8.2).

- **QRY-8.1** **SQL result binding.** Each output is named as E1-5.1 states. In the wide-table form, equal names, compared as E2-5.5 states, are allowed: each column keeps its name, and `result_schema` and the SQL carry every one of them unchanged. In the SQL form, equal names stay `E_NAME_COLLISION` (E2-5.5).
- **QRY-8.2** **References to outputs.** An `order_by` `output`, and a `partition_by` item or `order_by` `output` of a `rankings` entry, always name an output by its E1-5.1 name, whatever the binding. One that matches no output, or that matches two or more outputs, is `EQRY-10` (E2-5 row 12b), located at it. A rank output (RNK-3.4) never has the name of another output.
- **QRY-8.3** **JSON result binding.** With `result_binding: json`, each dimension and metric column of a wide-table query has, in `result_schema` (PLN-1), an `expression` and a `name`. `expression` is the entry's reference in the spelling of the model: the declared names of the dataset and of the field or metric, without the quotes of a delimited name (E0D-1.4), joined by `.`; each part is written bare when it was declared as a regular name whose text matches `[A-Za-z_][A-Za-z0-9_]*`, and otherwise between double quotes, with every `"` inside doubled (`orders.total_amount`, `"Order Lines".total`; a model metric has one part). `name` is the entry's alias as written, when it has one, and otherwise its `expression`. The SQL names each result column by that `name`. A rank column keeps its E1-5.1 name and has no `expression`. The grouping output of `grouping_sets` (QRY-4.7, SQG-9.3) has its `output` as written for `name` and no `expression`, and takes part in the `E_NAME_COLLISION` check of QRY-8.4 (E2-5 row 17a) by that name. An executor that returns the JSON result binding writes `columns` and `rows` from these members (EXE-3.5).
- **QRY-8.4** **JSON name collision.** With `result_binding: json`, two `result_schema` names that are equal as E2-5.5 compares them are `E_NAME_COLLISION`, located at the later of the two outputs, at E2-5 row 17a, so only for a query that raises no error of Layer 3 section 8 (section 3.8.2).
- **QRY-8.5** **SQL form.** The SQL form has the SQL result binding only. A SQL-form query compiled with `result_binding: json` is `E_INVALID_QUERY`, located at `/sql`, at E2-5 row 1 after the JSON Schema.

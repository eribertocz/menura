# E1 Parse the query

## E1-1 Purpose

Turn a query document, in either form, into one **query tree**. E1 checks the envelope and the
shape only. Every check that needs the model (names, filters, aliases, metrics) runs in E2, so
that error precedence is the same for both forms (E2-5).

## E1-2 Envelope

- **E1-2.1** The envelope is checked before JSON Schema validation, in this order: the document is JSON (`E_INVALID_QUERY`); `contract` and `contract_version` are supported (`EQRY-08`); exactly one of `query` and `sql` is present (`EQRY-01`); `time_zone` is a known IANA name (`EQRY-02`); every extension `version` is supported (`EQRY-06`). Then the document is validated against the query JSON Schema; any failure is `E_INVALID_QUERY`, located by JSON Pointer.
- **E1-2.2** Locations and members that cannot be read, as in CAT-9.1 and SEC-3.8. A document that is not valid UTF-8 JSON is `E_INVALID_QUERY` at the empty pointer, with line and column. A missing, non-string or unsupported `contract` or `contract_version` is `EQRY-08`, at `/contract` or `/contract_version`. `EQRY-01` is located at the empty pointer. An `alias` that contains a control character (U+0000 to U+001F, or U+007F) is `E_INVALID_QUERY`, located at it and reported with the JSON Schema (E2-5 row 1); in the SQL form, a quoted identifier that contains one does not parse (E1-4.5). No engine can be handed such a name. `EQRY-02` applies only to a `time_zone` that is a string, located at `/time_zone`; a missing or non-string `time_zone` is left to the JSON Schema. `EQRY-06` applies only to an extension whose `data.version` is an integer other than 1, located at that `version`; an entry whose `version` cannot be read is left to the JSON Schema. Before 0.5.0, `E_NOT_YET_SUPPORTED` for the SQL form (VS-2) is located at `/sql`, and `E_EMPTY_AGGREGATION_QUERY` at `/query`.
- **E1-2.3** A known IANA name is the exact spelling, compared as a sequence of code points, of a zone or a link of the IANA time-zone database the compiler bundles. That database's version is the one `producer` declares (E6-5.5). `europe/madrid` is therefore `EQRY-02`, and `US/Eastern` is accepted.
- **E1-2.4** A query read through the former contract name reports `WQRY-01` at `/contract`; an extension read through the former namespace reports it at that extension's `data/namespace`. They are reported only for a query that passes every check of this section and its JSON Schema, in that order, after the security context's warning (SEC-3.9). A query whose extension entry of ours uses the deprecated `vendor_name: COMMON` reports `WQRY-03` at that entry's `vendor_name` under the same conditions, after every `WQRY-01` (MDL-2.6). A query that uses the deprecated member `filter` reports `WQRY-02` at `/query/filter` under the same conditions, after every `WQRY-01` and `WQRY-03` (QRY-3.5).

## E1-3 Wide-table form

- **E1-3.1** Each dimension and metric string is parsed as a reference: `dataset.field`, `dataset.metric` (development-line models) or `metric` (QRY-3.2). A reference is split into parts at each `.` outside a delimited identifier. Each part is a delimited identifier when it starts and ends with `"`, read as in E0D-1.4, and a regular identifier otherwise. E1 never rejects a reference. A reference that names nothing is `E_NAME_NOT_FOUND` in E2 (E2-3.2), located at the reference. This includes one with an empty part, a malformed delimited part or more than two parts.
- **E1-3.2** Each filter is parsed as an expression of the E0F-2 language. Whether it is boolean, reads one dataset, and contains no aggregate, metric reference or window function is checked in E2. A filter text the grammar rejects is `E0F-01`, and one with a construct outside the subset is `E0F-02` (E0F-9.1), located at the filter. A window call (a call with `OVER`) is not outside the subset here: it is reported as `E_WINDOW_IN_WHERE` at E2-5 row 7 (E0F-2.4). These are checked right after the JSON Schema (E2-5 row 1): the entries of the query's `filters` (or its deprecated `filter`, QRY-3.5) first, then the entries of the extension `filters` (QRY-4.4), each list in index order, and the first failure is reported.
- **E1-3.3** Extensions are parsed as defined in QRY-4.
- **E1-3.4** **Filter members and count.** A wide-table query with both `filter` and `filters` is `E_INVALID_QUERY` at `/query/filter` (QRY-3.5), checked right after the JSON Schema and before the filter texts (E1-3.2). After the checks of row 1, a query whose own `filters` has two or more entries fails with `E_DEFERRED_MULTIPLE_FILTERS` (QRY-3.4, E2-5 row 1a), whatever its other parts; the entries of the extension `filters` never count. A deprecated `filter` (QRY-3.5) is one entry.

## E1-4 SQL form

The SQL form follows Apache Ossie Layer 2 with its exact semantics. Version 1 implements the
subset below, with the joins of the [SQL joins chapter](sql-joins.md) (SQJ, from 1.6.0);
anything else is `EQRY-05`, naming the construct. A construct is added only when
its Layer 2 semantics (row identity, measure input sets, no fan-out) are fully specified and
covered by the Layer 2 suite cases that test it.

| Clause | Version 1 subset |
|---|---|
| Statement | One `SELECT`. SQL comments are ignored and one trailing `;` is allowed. No `WITH`, set operators, subqueries, `DISTINCT` or window functions; from 1.8.0 the [nested queries chapter](sql-nesting.md) admits them (SQN-2). |
| `FROM` | One relation: `<model>.<dataset> [[AS] alias]`, where `<model>` is the model name, followed by the joins of SQJ-2. Without a join, references to the relation's fields and metrics MAY be unqualified or qualified by the alias or the dataset name; with a join, SQJ-2.4 applies. |
| `SELECT` items | A field of a relation; a scalar expression over fields of one relation (SQJ-2.6) (the E0F-2 language: operators, `CASE`, `CAST` (E0F-11) and the scalar functions of E0F-10); `AGG(metric)` or `MEASURE(metric)` of a metric exposed on a relation (QRY-5.2); a scalar expression over `AGG(…)` terms, literals and the same functions. An item that is not a plain field reference MUST have `AS alias` (`EQRY-13`). |
| `WHERE` | A boolean expression over fields of the relations of `FROM` (SQJ-2.7). |
| `GROUP BY` | Exactly the non-aggregated `SELECT` items, by expression or position, or `GROUP BY ALL`; from 1.8.0, also `ROLLUP`, `CUBE`, `GROUPING SETS` and `( )`, with the grouping items of the [grouping sets chapter](sql-grouping.md) (SQG). At least one `AGG(…)` item is required; without `GROUP BY`, every item MUST contain `AGG(…)` and the result is one row. |
| `ORDER BY` | Output names, positions, or an expression written exactly as a non-aggregated `SELECT` item (it sorts by that output), each with `ASC`/`DESC` and `NULLS FIRST`/`NULLS LAST`. An item that is none of these is `EQRY-05`. |
| `LIMIT` | A positive integer literal, with a total order (QRY-4.6). |

- **E1-4.1** Semantics are those of Layer 2 section 8.1 for one relation: each `AGG(alias.metric)` evaluates the metric over the rows of the relation that pass `WHERE` and fall in the group. This coincides with a single-branch wide-table plan, so both forms lower to the same logical plan (P5). With joins, the semantics are those of Layer 2 section 8.1 over the joined rows, planned as SQJ-5 states.
- **E1-4.2** An arithmetic expression over `AGG(…)` terms is evaluated per group after the terms, with the default derived-metric rules (division by zero yields NULL, DEV-6). Each `SELECT` item that is a scalar expression over `AGG(…)` terms is typed as a derived metric expression is (E0F, with each `AGG(metric)` of the metric's result type): a typing problem is reported with its E0F code (`E0F-03` to `E0F-09`) at E2-5 row 12b, located at `/sql`, so `AGG(m) LIKE '%'` over a numeric metric is `E0F-03`.
- **E1-4.3** Result columns keep the `SELECT` order.
- **E1-4.4** `DATE_TRUNC('<grain>', x)` has the semantics of QRY-4.1: ISO weeks starting Monday, truncation in the query `time_zone`.
- **E1-4.5** A SQL text that does not parse is `EQRY-05`, located at `/sql`; so is a text with an expression deeper than the bound of E0F-2.2, which the parser stops reading as soon as it passes the bound; the message gives the line and column of the failure within the SQL text, counted in code points.
- **E1-4.6** Until 1.8.0, a query with no `AGG(…)` item is `EQRY-05`. From 1.8.0 a block may have none (SQN-2.8, SQN-4.4).
- **E1-4.7** A non-aggregated `SELECT` item that `GROUP BY` does not list, or a `GROUP BY` position outside the `SELECT` items, is `EQRY-05`.
- **E1-4.8** Until 1.8.0, a `SELECT` item that mixes field references with `AGG(…)` terms is `EQRY-05`. From 1.8.0, SQN-4.2 replaces this rule.
- **E1-4.9** These checks need the model, so they run in E2 at their rows of E2-5: a relation of `FROM` whose `<model>` is not the model name is `E_NAME_NOT_FOUND` (row 3, SQJ-3.1); a metric named without `AGG(…)` is `E_METRIC_IN_DIMENSIONS` (row 4); `AGG(…)` of a field is `E_FIELD_IN_METRICS` (row 5). Each name is looked up by its position (E0D-2): the argument of `AGG(…)` or `MEASURE(…)` names a metric exposed on the relation it is qualified by (QRY-5.2, SQJ-3.3), and a field of the same name never takes precedence there; `E_FIELD_IN_METRICS` applies only when it names no such metric and names a field. Every other position names a field of the relation, and a metric of the same name never takes precedence there; `E_METRIC_IN_DIMENSIONS` applies only when it names no field and names an exposed metric. In each position, a field or metric the user is not authorized to use is looked up exactly as if it did not exist (E2-4.4), so the code reported never reveals an unauthorized name: outside `AGG(…)`, an unauthorized field `X` with an exposed metric `X` gives `E_METRIC_IN_DIMENSIONS`, as a missing field would; inside it, an unauthorized metric `X` with a field `X` gives `E_FIELD_IN_METRICS`, as a missing metric would.
- **E1-4.10** An `ORDER BY` item without a direction is `ASC`. One without `NULLS FIRST` or `NULLS LAST` sorts NULL as the largest value, as Apache Ossie does (expression language at the tracked commit): `NULLS LAST` for `ASC` and `NULLS FIRST` for `DESC`. Until 1.5.0 it was `NULLS LAST` in either direction (#761).
- **E1-4.11** **Order of E1 checks in the SQL form.** The first failure is reported, in this order: (1) a text that does not parse or a statement-level construct outside the subset, in text order; (2) each `SELECT` item in order: a construct outside the subset (an aggregate function other than `AGG`/`MEASURE`, `USER_ATTRIBUTE`), then E1-4.8, then `EQRY-13`; (3) E1-4.6; (4) `WHERE`; (5) each `GROUP BY` entry in order, then the first non-aggregated item that `GROUP BY` does not list (E1-4.7); (6) `ORDER BY`; (7) `LIMIT`. A `GROUP BY` entry names an item by expression or position only, never by output name. `WHERE` with `AGG(…)`, an aggregate function or `USER_ATTRIBUTE` is `EQRY-05`. Each relation of `FROM` that does not have exactly two parts is `EQRY-05`, except a relation of one part that names a CTE from 1.8.0 (SQN-2.2). With joins, SQJ-2.8 adds the checks of SQJ-2 to this order; with grouping elements or grouping items, SQG-4.1 adds those of SQG; from 1.8.0, SQN-2.8 adds those of nested queries. An E1-4.12 error is reported at the step of the clause that contains it. A field qualified by the `FROM` alias or dataset name and the same field unqualified are the same item for `GROUP BY` and `ORDER BY`. A `LIMIT` integer above 2^63 − 1 is `EQRY-05`.
- **E1-4.12** A scalar expression of the SQL form that parses but is invalid (types, unknown function) gets the same code as the same expression in the wide-table form, located at `/sql`.

## E1-5 Query tree

| Element | Content |
|---|---|
| Dimensions | A field reference with optional time grain, or (SQL form) a scalar expression over fields of one relation (SQJ-2.6); each with its output name |
| Metrics | Reference or inline expression over metrics, output name |
| Filters | The query filter (QRY-3.4), when there is one, and the extension filters (QRY-4.4), as parsed expressions (E2 assigns each to its dataset) |
| Date range | Absolute bounds as written, or the relative range as written (resolved in E2, which raises `EQRY-03` without `reference_time`) |
| Time zone, reference time | `time_zone` (a known name, E1-2.3) and `reference_time` when present (an RFC 3339 instant); E2 uses them to resolve relative ranges (QRY-4.2), and E4 and E6 to truncate time grains (E6-5.2) |
| Paths | Relationships chosen by the query |
| Joins | SQL form: the relations of `FROM` in order, each with its join kind and `ON` condition (SQJ-2) |
| Grouping sets | SQL form: the grouping sets in their order (SQG-2.3) and the grouping items (SQG-3) |
| Order, limit | If present |
| Rankings | The `rankings` entries as written (RNK-2) |
| Column order | Wide-table form: dimensions, then metrics (Layer 3 section 3.6), then the rank outputs in `rankings` order (RNK-3.5). SQL form: `SELECT` order. |
| Origin | Location of each element in the input |

- **E1-5.1** Output names are the alias as written, or else the last part of the reference as written: never normalized, and without the quotes of a delimited part (`orders."Net Amount"` gives `Net Amount`). Collisions are checked in E2. With the JSON result binding, the names of `result_schema` are those of QRY-8.3; the names of this rule still serve the references of QRY-8.2.

## E1-6 Diagnostics

| Code | Condition |
|---|---|
| `E_INVALID_QUERY` | Not JSON, or fails the JSON Schema |
| `E_DEFERRED_MULTIPLE_FILTERS` | Two or more entries in the query's `filters` (E1-3.4) |
| `E_EMPTY_AGGREGATION_QUERY` | No dimensions and no metrics |
| `EQRY-01`, `EQRY-02`, `EQRY-05`, `EQRY-06`, `EQRY-08`, `EQRY-13` | As in QRY-7 |
| `E0F-01`, `E0F-02` | A filter text does not parse, or uses a construct outside the subset (E1-3.2) |
| `WQRY-02` | Warning: the deprecated member `filter` (QRY-3.5) |
| `WQRY-03` | Warning: the deprecated `vendor_name: COMMON` of our extension entry (MDL-2.6) |
| `E_NOT_YET_SUPPORTED` | Before 0.5.0: the query uses the SQL form (VS-2) |

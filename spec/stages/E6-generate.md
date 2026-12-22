# E6 Generate SQL

## E6-1 Purpose

Turn the optimized logical plan into the compiled plan ([contract](../contracts/compiled-plan.md))
for the target dialect. Priorities, in order: correct, then fast, then readable.

## E6-2 Input and output

| | Content |
|---|---|
| Input | Optimized logical plan, dialect (`duckdb` or `clickhouse`, E6-7), producer metadata |
| Output | Compiled plan: SQL, parameters, result schema, cache key, limits, lineage, explanation |

## E6-3 Structure of the generator

- **E6-3.1** One generator per dialect, each in its own crate. A generator only translates plan nodes; it never decides semantics.
- **E6-3.2** All dialect knowledge (quoting, function names, casts, truncation, NULL ordering) lives in the generator. No other stage mentions a dialect (S4).

## E6-4 SQL rules (all dialects)

| ID | Rule |
|---|---|
| E6-4.1 | One read-only statement: `SELECT`, optionally with `WITH`. |
| E6-4.2 | Every value from the query or the security context is a positional bound parameter (`$1`, `$2`, …). There is one parameter per literal occurrence in the query, shared by every branch and node that uses it. Parameters are numbered in order of first appearance in the generated SQL. |
| E6-4.2a | A parameter bound from a literal of the query has the literal's own logical type, as E0.f types literals (E0F-2 literal table): `100` is an integer of 64 bits, signed; `1.50` is `decimal(3,2)`; `DATE '2026-01-01'` is `date`; a string is `text`. Its `value` is encoded as CON-4 requires. |
| E6-4.2b | A comparison between a `timestamp` operand and a `date` parameter (the bounds of QRY-4.2) converts the date to the start of that day: for `timestamp with time zone`, local midnight in the query `time_zone` (`CAST(CAST($n AS DATE) AS TIMESTAMP) AT TIME ZONE CAST($tz AS VARCHAR)`); without time zone, the same wall-clock midnight (`CAST(CAST($n AS DATE) AS TIMESTAMP)`). No implicit cast is left to the engine (E6-4.10). |
| E6-4.2c | **Typed parameters.** Every use of a parameter is written `CAST($n AS <type>)`, where `<type>` is the DuckDB name of the parameter's logical type (E6-5.6), so that no overload or implicit cast depends on how an executor binds the value (E6-4.10). This holds for query values, attributes (lists included: `unnest(CAST($n AS VARCHAR[]))`), the reference time and the reference date, and the query time zone (`CAST($tz AS VARCHAR)`). |
| E6-4.3 | Identifiers are always quoted. A dataset `source` that is a relation name is parsed as an SQL qualified name (quoted parts may contain dots) and each part is quoted. A table source object is read as its canonical text (OSS-5.6), so each `identifier` part is one quoted part, kept as written. A `source` is a query if its text, after leading whitespace, starts with the word `SELECT` or `WITH` (case-insensitive) followed by a character that cannot continue an unquoted identifier (anything but a letter, a digit, `_` or `$`) or by the end of the text; otherwise it is a relation name, so `withdrawals.main.entries` is a relation. A query `source` is emitted as a parenthesized subquery; it MUST be a single read-only `SELECT`, checked at load (`E0D-08`). |
| E6-4.4 | Every plan node becomes a named common table expression in the order of E6-4.12, so the SQL reads top-down and each step is inspectable. |
| E6-4.5 | Every metric result is cast to its fixed result type (E0F-5). |
| E6-4.6 | Every division outside derived metrics, and every division (`/` and `%`) inside a derived metric with `on_division_by_zero: null` (DER-3.1), is generated as `CASE WHEN d = 0 THEN NULL ELSE n / d END` (E0F-6). |
| E6-4.6a | Inside a derived metric with `on_division_by_zero: error` (DER-3.1), a division (`/`, `%` and `MOD`) is generated as `CASE WHEN d = 0 THEN error('RDER-01: division by zero in metric <name>') ELSE n / d END` (EXT-1), where `<name>` is the normalized name of the derived metric. With either behavior, a NULL denominator gives NULL, and the result is cast to its E0F-5a type. |
| E6-4.6b | A runtime condition of a semi-additive metric (ADD-7, `RADD-01` to `RADD-04`) is raised in SQL as `error('RADD-0n: <condition> in metric <name>')` (EXT-1), where `<condition>` is the code's condition text in ADD-7 with its backticks removed and `<name>` is the normalized name of the metric. The code-and-message text is a literal (E6-4.11). Conditions count only rows the user may see (E2-4.9). When several conditions hold, the lowest code is raised (`RADD-01` before `RADD-02` before `RADD-03` before `RADD-04`), whatever the row order. A condition counts wherever it occurs in the queried range (ADD-4.7), even in a period that `first` or `last` does not select. |
| E6-4.7 | Stitching compares keys with `IS NOT DISTINCT FROM`, and missing branch rows are detected with a presence column, never by `COALESCE` of a value that can be NULL (Apache Ossie Layer 3, 5.5). |
| E6-4.8 | `ORDER BY` always writes `NULLS FIRST` or `NULLS LAST` explicitly. |
| E6-4.9 | Formatting is fixed: keywords upper case, one clause per line, two-space indentation, no trailing spaces. Identical plans give byte-identical SQL (P3). |
| E6-4.10 | The SQL MUST NOT depend on session settings. Division is generated with explicit operand casts to the result type of E0F-5a; time-zone conversions use `AT TIME ZONE` with the query time zone as a bound parameter (E6-4.2c); no implicit cast between `timestamp with time zone` and `timestamp` or `date` is ever left to the engine. |
| E6-4.11 | Literals are generated only for values from closed sets or already validated: grain names, `LIMIT` integers, `keep` integers (RNK-2.5), constants written in the model, the integer arguments that E0.f requires to be literals and that fix a result type or a part (`ROUND` and `TRUNC` precision, `SPLIT_PART` part number, `PERCENTILE_*` fraction), wherever they are written, the boolean constants `TRUE` and `FALSE` that E4 introduces for row policies (E4-6.2, E4-6.4), the constants that E4 and E6 introduce: the empty-input value of an aggregate (for example `0` for `COUNT`, E4-5.0b), the presence-column constant (E6-4.7), the integer constants of the period index of WIN-4.1 and the code-and-message text of a runtime error raised in SQL (EXT-1, E6-4.6a, E6-4.6b, for example `error('RDER-01: …')`); and `NULL`, which carries no value. Every other value is a bound parameter. |
| E6-4.12 | **Multi-node plans.** The columns of a `Scan` that is not the home `Scan` are prefixed by a short name of their join instance (E3-4.2a): a name of bounded length that the generator assigns deterministically (E6-4.9), never the instance's sequence of relationships, so the length of a column name does not grow with the length of its path; a join instance of a SQL-form query keeps the name of its relation (SQJ-4.1). These names are internal: result columns keep their `result_schema` names (PLN-1), and lineage (PLN-4) and the explanation (PLN-7) never show them; in a SQL-form query with a join, every `Scan` is a join instance (SQJ-4.1), and each measured instance has its own identity column (SQJ-5.1). Synthesized columns (the row identity of E4-4.0f, the presence column of E6-4.7) use the `menura.` prefix that source columns already use, made unique the same way, so they cannot collide with a field. `Join`, `SemiJoin`, `Deduplicate`, `Stitch`, `Population`, `Snapshot`, `Periods`, `ToDate`, `Window` and `Lookup` nodes have model origin, so model constants in them are literals and query values are parameters (E6-4.11). Common table expressions are emitted in depth-first post-order, the inputs of a node in operand order: `Join` left then right, `Stitch` branches in branch order (E3-4.3), `SemiJoin` its input then its path, `Snapshot` its input then expected, `Lookup` its result then its value, `Window` its input then the result it reads its keys from, `Rank` its input; a node already emitted is not emitted again. |
| E6-4.13 | `Join` and `SemiJoin` keys of two different types that E0F-05 accepts are compared in their common type of E0F-3.1, with explicit casts on both sides (E6-4.10). |
| E6-4.14 | The SQL shape of `Join`, `SemiJoin`, `Deduplicate`, `Population`, `Snapshot`, `Periods`, `ToDate`, `Window`, `Rank` and `Lookup` is internal to the generator and fixed by golden files. Their semantics are normative: the meanings of E4-3, the group and identity of E4-4.0f, the visibility of E4-6.5a, the coverage of VAL-2.7 and the matching of VAL-2.8 along a temporal relationship (VAL-2.22), the semi-additive evaluation of E4-7, the context rules of E4-8, the window rules of WIN-4, the ranking rules of RNK-4, the join kinds, conditions and padded rows of SQJ-5, and a NULL foreign key never matches in a `SemiJoin`. The shifted `date_range` bounds of E4-8.4 are computed in SQL from the query's parameters, never bound as new values. **Pruning.** The common table expression of a `Join` carries a column of its inputs only while a later `Join` condition, filter, aggregate, row-policy node or output reads it, so the SQL grows as R14 states. Short instance names (E6-4.12) and pruning change only the SQL text, never the rows, parameters, result schema, lineage or explanation. |
| E6-4.15 | **Summary scans.** A `Scan` of a summary reads its `source` like any relation. Each recomposed component (SUM-3.1) is cast to the result type of the base component (E0F-5), so the result schema and values are the same as from the base: `CAST(COALESCE(SUM(c), 0) AS BIGINT)` for `COUNT`; `SUM` over a 128-bit integer or `decimal(38,s)` keeps that type; `AVG` divides the exact recomposed sum by the recomposed count, cast as E0F-5 states. |
| E6-4.16 | **Output names.** The outermost `SELECT` names each result column by its `result_schema` name, equal names included (QRY-8.1): an output is never renamed, and the names of the columns inside the common table expressions are the generator's own (E6-4.14), so equal output names never make a reference of the statement ambiguous. |

## E6-5 DuckDB

| ID | Rule |
|---|---|
| E6-5.1 | Identifiers are quoted with double quotes. |
| E6-5.2 | Time grains use `date_trunc('<grain>', x)` evaluated in the query `time_zone`; ISO weeks use `date_trunc('week', x)`, which starts on Monday. For `timestamp with time zone`, the value is first converted to the query time zone. Because DuckDB returns a timestamp when truncating a date, the result is cast back to `DATE` for date fields. |
| E6-5.3 | List parameters are bound as DuckDB lists and tested with `x IN (SELECT unnest(CAST($n AS T[])))` and `x NOT IN (SELECT unnest(CAST($n AS T[])))`, `T` the element type (E6-4.2c), which keep standard NULL semantics (`2 NOT IN (1, NULL)` is NULL). |
| E6-5.4 | The generated SQL is verified in CI by execution on the DuckDB version pinned by the project, with non-default session settings (`TimeZone` not UTC, `integer_division = true`) to prove E6-4.10. |
| E6-5.5 | The compiled plan's `producer` declares, as `tzdata_version`, the IANA time-zone database version the compiler used to check zone names and resolve relative ranges. The engine's own time-zone data is governed by EXE-6. |
| E6-5.6 | `result_schema.physical_type` is the DuckDB name of the column's logical type in the CAT-4.4 table: the first name of its row (`BIGINT`, `VARCHAR`, `TIMESTAMP`, …), `DECIMAL(p,s)` with its numbers, `TIMESTAMP WITH TIME ZONE`, and `<element>[]` for a list (`VARCHAR[]`). |
| E6-5.7 | A parameter bound from a security attribute has the `logical_type` of its declaration (SCY-2.2): `text` → `text`; `integer` → `integer` of 64 bits, signed; `decimal(p,s)` → `decimal` with `precision` p and `scale` s; `date` → `date`; `boolean` → `boolean`; `list<T>` → `list` whose `element` is the mapping of `T`. Its `value` is encoded as CON-4 requires. |
| E6-5.8 | **`REGEXP_LIKE`.** `REGEXP_LIKE(s, pattern)` (E0F-12) is generated as `regexp_matches(s, pattern)`, which is RE2 with its default flags and a partial match; never as `regexp_full_match`, which requires the whole text to match, and never with an options argument. |

## E6-6 Other outputs

- **E6-6.1** The result schema, cache key, lineage, explanation and audit record are built as specified in PLN-1 to PLN-6.
- **E6-6.2** Integrity-check queries (E0H-4) are generated by this same generator, called by `core`.

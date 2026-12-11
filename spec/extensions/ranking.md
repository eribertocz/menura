# Extension: ranking and top N per group

**Key:** `rankings` · **Attached to:** Query

## RNK-1 Purpose

Rank the result rows of a query by its own outputs, within groups of its dimensions, and keep
the first N of each group, so that every consumer gets the same deterministic answer in
standard SQL on every engine (P3). Apache Ossie Layer 3 lists result-level window functions,
sorting and limits as future options and lets an engine answer them only on an explicit
request (Apache Ossie Layer 3, section 9 and Appendix A.1); this extension is such a request, and
is deprecated when Apache Ossie defines ranking natively (section 4.3).

| ID | Rule |
|---|---|
| RNK-1.1 | **A query extension.** `rankings` is a key of the query's compiler extension (QRY-4). It is never a model metric: a rank depends on which result rows exist, not on source rows, so it cannot be reused at another grouping or read by a derived, context or window metric. |
| RNK-1.2 | **Non-portable.** A ranked result breaks Apache Ossie guarantee S6: a filter can bring a row into the first N by removing another. It is reported as compiler behavior, never as Apache Ossie behavior (OSS-2.6). |
| RNK-1.3 | **SQL form.** The SQL form has no extensions. A window function in it stays `EQRY-05` (E1-4) until F28 adds it with its Layer 2 suite cases; it will then lower to the same `Rank` node (P5). |

## RNK-2 Schema

```json
{"nonportable_extensions": [{"vendor_name": "COMMON", "data": {"namespace": "menura", "version": 1,
  "rankings": [
    {"output": "rank_in_region", "partition_by": ["region"],
     "order_by": [{"output": "revenue", "direction": "desc", "nulls": "last"},
                  {"output": "product", "direction": "asc", "nulls": "last"}],
     "method": "rank", "keep": 3}
  ]}}]}
```

`rankings` is a non-empty list of entries:

| ID | Key | Required | Meaning |
|---|---|---|---|
| RNK-2.1 | `output` | Yes | Output name of the rank column, read as an alias (E1-5.1). |
| RNK-2.2 | `partition_by` | No | Non-empty list of output names of query **dimensions**. Absent: the whole result is one partition. An item named twice partitions as if named once. |
| RNK-2.3 | `order_by` | Yes | Non-empty list of `{output, direction, nulls}`, in the shape of QRY-4.5: `output` names a dimension or metric output, `direction` is `asc` or `desc`, `nulls` is `first` or `last`. There are no defaults. An output named again after its first item changes no rank. |
| RNK-2.4 | `method` | Yes | `rank` (ties share a rank and leave gaps: 1, 1, 3) or `dense_rank` (no gaps: 1, 1, 2). |
| RNK-2.5 | `keep` | No | A positive integer N, read as `limit` is (QRY-4.6): keep only the rows whose rank is at most N. |
| RNK-2.6 | — | — | Any other key, a missing required key, an empty list, a value outside its set or a `keep` that is not a positive integer is `E_INVALID_QUERY`, checked with the JSON Schema (E1-2.1). `row_number` is outside the set (RNK-4.6). |

## RNK-3 References

| ID | Rule |
|---|---|
| RNK-3.1 | **Outputs only.** `partition_by` items and `order_by` `output` values name output names of the query, compared as E2-5.5 states; one that names none is `EQRY-10`. A ranking never names a model field or metric, so it uses no dataset and needs no authorization of its own (E2-4.1): every output it reads was authorized when it was bound (E2-4). |
| RNK-3.2 | **Partition by dimensions.** A `partition_by` item that names a metric output or a rank output is `EQRY-14`. |
| RNK-3.3 | **No rank of a rank.** An `order_by` item that names a rank output, its own included, is `EQRY-14`. Ranks are independent (RNK-4.5). |
| RNK-3.4 | **Rank outputs are outputs.** A rank output takes part in E2-5.5: it collides with any other output name (`E_NAME_COLLISION`), and the query `order_by` may name it (QRY-4.5). It never satisfies the total-order requirement of `limit`, which names dimension outputs (QRY-4.6). |
| RNK-3.5 | **Column order.** Rank outputs follow the metrics, in `rankings` order (E1-5). |

## RNK-4 Meaning

Let R be the rows the query returns without `rankings`, `order_by` and `limit`: the stitched
result (E4-5) after every `Lookup` (E4-8.7) and the evaluation of every metric (E4-5.0c), each
output holding its value as returned, after the cast to its result type (E6-4.5). For one entry,
let P be its `partition_by` outputs and O = (o<sub>1</sub>, …, o<sub>m</sub>) its `order_by` items.

| ID | Rule |
|---|---|
| RNK-4.1 | **Equality.** Two values of an output are equal when both are NULL, or both are not NULL and compare equal in their logical type; a float NaN equals NaN (E6-7.14). |
| RNK-4.2 | **Partition.** The partition of a row r is the set of rows of R equal to r on every output of P (RNK-4.1). The NULL group of a dimension (E4-4.1) is one partition value like any other. |
| RNK-4.3 | **Precedence.** A row s **precedes** r when, at the first item o<sub>i</sub> on which they are not equal: both values are non-NULL and s's is smaller for `asc`, larger for `desc`; or s's value is NULL and `nulls` is `first`; or r's value is NULL and `nulls` is `last`. Values compare in their logical type: numbers by value (a NaN is larger than every other number), text by Unicode code point (QRY-4.5), `false` before `true`, dates and timestamps in time order, `uuid` as its canonical text (E6-7.14). Rows equal on every item of O are **peers**. |
| RNK-4.4 | **Rank.** With `method: rank`, the rank of r is 1 + the number of rows of its partition that precede r. With `dense_rank`, it is 1 + the number of distinct peer classes of its partition whose rows precede r. Peers have the same rank. The type is a 64-bit signed integer, never NULL. |
| RNK-4.5 | **Simultaneous.** Every entry is ranked over the same rows R. A `keep` never changes another entry's input, and ranks are not renumbered after rows are removed. |
| RNK-4.6 | **Determinism.** The rank of a row depends only on the values of R, never on the order in which the engine reads rows. A rank that numbers peers one by one (`ROW_NUMBER`) would depend on it; under an order where no two rows are peers it equals `rank`. To get at most N rows per partition, order by outputs that leave no peers, for example the metric and then every dimension not in `partition_by`: result rows are unique by their dimensions (E4-5.0a), so such an order has no peers. |
| RNK-4.7 | **Keep.** A row of R is returned only if, for every entry with `keep` N, its rank in that entry is at most N. With `rank`, a partition keeps more than N rows when peers share rank N; with `dense_rank`, it keeps every row of the first N peer classes. |
| RNK-4.8 | **Row order.** A ranking never orders the result: without `order_by` the order is undefined (E4-9.2). `order_by` and `limit` apply to the rows `keep` returns, so `limit` is a global cut after the per-partition cut. |

## RNK-5 Interactions

| ID | Rule |
|---|---|
| RNK-5.1 | **Filters and `date_range`.** They restrict source rows before aggregation, as always; the ranking ranks the rows they leave. A row outside the filters has no rank, and a filter can change which rows rank first (RNK-1.2). |
| RNK-5.2 | **Context and window metrics.** Their values are those of the unranked query: context and window queries ignore `rankings` (E4-8.2, WIN-6.1), so a `share_of_total` among the first 3 products is the share of the total of every product, and the `keys` of a `Window` are taken before the ranking (WIN-6.3). Ordering by a context or window metric output ranks by its returned value. |
| RNK-5.3 | **Derived metrics.** A derived metric is ranked by its returned value, NULL from a division by zero (DER-3.1) included, placed by `nulls`. |
| RNK-5.4 | **Security.** R holds only rows built from visible rows (E4-6.5) and authorized outputs. A rank counts only rows of R, so it equals the rank the user could compute from the unranked result, and reveals neither the existence nor the number of hidden rows: a user whose policies hide the first region sees the second ranked 1. A rank column is restricted as the outputs it reads are, so it needs no restriction of its own. |
| RNK-5.5 | **Summaries.** A ranking changes no branch, so a branch uses a summary under the conditions of E5-3.5 as without it. |
| RNK-5.6 | **Multiple rankings.** Entries are independent (RNK-4.5); `keep` of several entries is their conjunction. Two entries may be identical except for `output`. |
| RNK-5.7 | **Without dimensions.** A query without dimensions has one row, ranked 1. A dimension-only query may rank by dimension outputs. |

## RNK-6 Planning

| ID | Rule |
|---|---|
| RNK-6.1 | **Position.** After the query's `Stitch` (or single branch), its `Lookup` nodes (E4-8.7) and the `Project` that evaluates its outputs (E4-5.0c), a query with `rankings` gets one `Rank` node with every entry in index order, then, when an entry has `keep`, one `Filter` (E4-3.3) whose predicate is the conjunction, in index order, of `rank ≤ N` for each such entry. `Sort` and `Limit` (E4-9) follow. |
| RNK-6.2 | **`Rank` node.** `Rank(input, rankings)` adds to each row of `input` one column per entry, whose value is RNK-4.4 computed over every row of `input`. It never adds or removes a row. |
| RNK-6.3 | **Context and window queries.** Q<sub>C</sub> (E4-8.2) and Q<sub>W</sub> (WIN-6.1) never have `rankings`. |
| RNK-6.4 | **Optimization.** No rewrite of E5 removes, moves or changes a `Rank` or its `Filter`; E5-3.1a never counts a rank output as a column read by a branch. |
| RNK-6.5 | **Explanation.** E4 records one `RNK-6.5` entry per `rankings` entry, in index order, subject `output:<name>` of its rank output (PLN-7.2). `decision` is `rank, keeps the first rows` or `rank, removes no rows` with `dense_rank` in place of `rank` for that method, the first when the entry has `keep`; `reason` names the `partition_by` outputs and each `order_by` output with its direction and NULL placement, never the `keep` value (PLN-4.2). |
| RNK-6.6 | **Lineage.** A rank column's `model_inputs`, `physical_inputs` and `security_policies` are the union, without duplicates and ordered as PLN-4.4, PLN-4.5 and PLN-4.7 state, of the same members of the lineage entries of its `partition_by` and `order_by` outputs. Its `summary` follows PLN-4.6 over the branches behind those outputs (PLN-4.8). `keep` changes no other column's lineage. |
| RNK-6.7 | **Result schema.** Each rank output is a `result_schema` column with `role: rank` (PLN-1), a 64-bit signed integer, never nullable (RNK-4.4). `role: rank` appears only in the plan of a query that has `rankings`, so a consumer that never sends `rankings` never meets the value; that is why widening the `role` set is a minor change of the compiled plan contract (architecture section 3.3). |

## RNK-7 Generation

| ID | Rule |
|---|---|
| RNK-7.1 | **Window functions.** `Rank` is generated as one common table expression (E6-4.4) over its input, with the standard `RANK()` or `DENSE_RANK()` window function per entry, `PARTITION BY` its `partition_by` outputs and `ORDER BY` its `order_by` outputs, each with `ASC`/`DESC` and an explicit `NULLS FIRST`/`NULLS LAST`, as E6-4.8 requires of a query `ORDER BY`, cast to the 64-bit signed integer type of the dialect (E6-4.5). It reads the outputs after their cast (RNK-4), never the components. |
| RNK-7.2 | **Keep.** The `Filter` of RNK-6.1 is a separate common table expression with a `WHERE` over the rank columns; `QUALIFY` is never generated. `keep` integers are literals (E6-4.11). |
| RNK-7.3 | **Origin and order.** `Rank` has query origin and holds no value. Its input is emitted before it (E6-4.12). The SQL shape is fixed by golden files (E6-4.14); its meaning is RNK-4. |
| RNK-7.4 | **ClickHouse.** `rank()` and `dense_rank()` return an unsigned integer and are cast to `Int64` (E6-7.9). Partition keys compare NULL equal to NULL (E6-7.4) and NaN equal to NaN (E6-7.14); order keys follow E6-7.14 (NaN after every number, `uuid` as text) and E6-7.15; text compares by bytes of UTF-8, which is code-point order. No setting that is experimental or absent from E6-7.8 is needed. |

## RNK-8 Diagnostics

| Code | Stage | Condition |
|---|---|---|
| `E_INVALID_QUERY` | E1 | The shape of RNK-2.6, checked with the JSON Schema |
| `E_NAME_COLLISION` | E2 (row 9) | A rank output collides with another output name (RNK-3.4) |
| `EQRY-10` | E2 (row 12b) | A `partition_by` item or `order_by` `output` of a `rankings` entry names no output (RNK-3.1) |
| `EQRY-14` | E2 (row 12b, after `EQRY-04`) | A `partition_by` item names a metric or rank output (RNK-3.2), or an `order_by` item names a rank output (RNK-3.3) |

### RNK-8.1 Validation details

| ID | Rule |
|---|---|
| RNK-8.1.1 | **Locations.** `E_NAME_COLLISION` is located at the entry's `output`; `EQRY-10` and `EQRY-14` at the offending `partition_by` item or `order_by` item. |
| RNK-8.1.2 | **Query order.** `rankings` entries come after `limit` in query order (E2-5.3); within an entry: `output`, the `partition_by` items, then the `order_by` items, each in index order. |
| RNK-8.1.3 | **No new runtime or E4 code.** Every condition is known in E2 (P6); the generated SQL raises no runtime error. |

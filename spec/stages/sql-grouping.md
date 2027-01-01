# Grouping sets

**Since:** 1.8.0 · **Stages:** E1 to E6 · **Apache Ossie basis:** Layer 2 sections 7.4 and
8.1, exact semantics; suite cases `a08_group_by_all_skips_measures` and
`a09_rollup_not_average_of_averages`

## SQG-1 Purpose

Let a SQL-form query (QRY-5) ask for subtotals of several levels in one request with
`ROLLUP`, `CUBE` and `GROUPING SETS` (F3), and tell a subtotal row from a NULL group with
`GROUPING()`. Apache Ossie Layer 2 states that grouping ranges over fields and that the
grouping sets the level at which each measure is reported (section 7.4), and that each
`AGG(…)` is evaluated over the source rows from which the rows of its group derive (section
8.1). So a subtotal is evaluated over its own rows, never computed from the values of finer
groups: the total of an average is the average over every row, not an average of averages
(suite case `a09`). Every rule of this chapter applies to a SQL-form query with or without a
join; a query whose `GROUP BY` has no grouping element of SQG-2 is compiled as E1-4 and SQJ
state.

| ID | Rule |
|---|---|
| SQG-1.1 | **Scope.** This chapter extends the `GROUP BY` clause of E1-4 with the grouping elements of SQG-2 and the `SELECT` items with the grouping items of SQG-3. The wide-table form gets grouping sets through the non-portable extension of SQG-9, because Apache Ossie Layer 3 lists grouping sets among its possible future options (Layer 3 appendix A.1); a wide-table query without it is unchanged. |
| SQG-1.2 | **Meaning.** A query with grouping sets S1 … Sn (SQG-2.3) returns the rows of the queries Q1 … Qn, concatenated in that order, where Qi is the query with its `GROUP BY` replaced by the keys of Si, every non-aggregated `SELECT` item that is not a key of Si replaced by NULL of its type, and every grouping item (SQG-3) replaced by its value for Si. This is the definition of standard SQL, and each `AGG(…)` of Qi is evaluated as Layer 2 section 8.1 states for the groups of Qi. `ORDER BY` and `LIMIT` apply to the concatenated rows, not to each Qi. |

## SQG-2 Grouping elements

```
group_by      := GROUP BY ALL
               | GROUP BY element { , element }
element       := key
               | ROLLUP ( key { , key } )
               | CUBE ( key { , key } )
               | GROUPING SETS ( set { , set } )
               | ( )
set           := key | ( key { , key } ) | ( )
key           := a non-aggregated SELECT item, by expression or position (E1-4)
```

| ID | Rule |
|---|---|
| SQG-2.1 | **Keys.** A key names a non-aggregated `SELECT` item as a `GROUP BY` entry of E1-4 does: by an expression written exactly as the item, or by its position. A key that names no such item is `EQRY-05`, as E1-4.7 states for a `GROUP BY` entry. Every non-aggregated `SELECT` item MUST be a key of at least one element; otherwise E1-4.7 applies. A key names a field or an expression over fields, never a metric: grouping is not defined over measures (Layer 2 section 7.4), so a metric named as a key is reported where its `SELECT` item is (`E_METRIC_IN_DIMENSIONS`, E1-4.9). |
| SQG-2.2 | **Element sets.** Each element stands for a list of sets of keys: a key for the one set {key}; `ROLLUP (k1, …, kn)` for {k1 … kn}, {k1 … kn−1}, …, {k1}, {} in that order; `CUBE (k1, …, kn)` for the 2^n subsets, the m-th (m from 0 to 2^n − 1) holding each ki for which bit n − i of m is 0, so `CUBE (a, b)` stands for {a, b}, {a}, {b}, {} in that order; `GROUPING SETS (…)` for its sets as written, in that order; `( )` for the one empty set {}. A key written twice in one set counts once. |
| SQG-2.3 | **Grouping sets.** The grouping sets of the query are the sets of the cross product of the lists of its elements, in text order: for elements E1 … Ek, each combination of one set of each Ei, taken with E1 varying slowest, gives the union of its sets. So `GROUP BY a, ROLLUP (b, c)` has the sets {a, b, c}, {a, b}, {a}. Equal sets are all kept, in their order, as standard SQL keeps them: `GROUPING SETS ((a), (a))` returns the rows of {a} twice. |
| SQG-2.4 | **Bound.** A query with more than 64 grouping sets (SQG-2.3) is `EQRY-05`, located at `/sql`, its message giving the number of sets. Reason: each set is a query of its own (SQG-1.2), so the cost of compilation and execution grows with their number; `CUBE` of six keys has 64 sets. |
| SQG-2.5 | **Outside the subset.** `ROLLUP`, `CUBE` or `GROUPING SETS` inside `ROLLUP`, `CUBE` or `GROUPING SETS`; a `ROLLUP` or `CUBE` with no key; `ALL` together with another element; and a parenthesized list of keys as an element outside `GROUPING SETS` are `EQRY-05`, naming the construct. |
| SQG-2.6 | **GROUP BY ALL.** `GROUP BY ALL` is unchanged (E1-4): it groups by every non-aggregated `SELECT` item and is one grouping set. A metric is never a grouping column under it (suite case `a08`): a metric outside `AGG(…)` is `E_METRIC_IN_DIMENSIONS` (E1-4.9) whatever `GROUP BY` says. |

## SQG-3 Grouping items

| ID | Rule |
|---|---|
| SQG-3.1 | **GROUPING.** `GROUPING (k1, …, kn)`, with 1 to 31 arguments, each a key of SQG-2.1 written as an expression (never a position), is of the logical type `integer` and never NULL. In a row of grouping set S, its value has bit n − i set when ki is not a key of S, so `GROUPING (a)` is 1 in a row where `a` is a subtotal and 0 in a row grouped by `a`, whatever the value of `a`. It is the function of standard SQL. Apache Ossie Layer 2 does not name it; Layer 3 names it as the way to tell subtotals from NULL groups (appendix A.1). |
| SQG-3.2 | **Grouping items.** A *grouping item* is a `SELECT` item that is a scalar expression over `GROUPING (…)` terms and literals, with the operators, `CASE`, `CAST` and the scalar functions of E0F-2, E0F-10 and E0F-11. It MUST have `AS alias` (`EQRY-13`). It is neither a dimension nor a metric: `GROUP BY` does not list it, and E1-4.6 still requires an `AGG(…)` item. It is typed as E1-4.2 types an expression over `AGG(…)` terms, each `GROUPING (…)` term being of type `integer`; a typing problem is reported with its E0F code at E2-5 row 12b, located at `/sql`. |
| SQG-3.3 | **Without grouping sets.** In a query whose `GROUP BY` has one grouping set, or no `GROUP BY`, a grouping item is allowed and each `GROUPING (…)` term is 0, as standard SQL states. |
| SQG-3.4 | **Positions.** `GROUPING (…)` anywhere else than in a grouping item is `EQRY-05`: in `WHERE`, in `ON`, in `GROUP BY`, inside `AGG(…)` or `MEASURE(…)`, and in a `SELECT` item that also reads a field or an `AGG(…)` term (as E1-4.8 states for mixing). `ORDER BY` sorts by a grouping item through its output name or its position (E1-4). A `GROUPING (…)` argument that is not a key of SQG-2.1, or a position, is `EQRY-05`, and so is a call with no argument or more than 31. |
| SQG-3.5 | **Total order.** Up to 1.8.0 (from 1.9.0 SQN-4.9a completes the order, and this rule does not apply), with `LIMIT`, the `order_by` of QRY-4.6 MUST also include, for each key that is absent from at least one grouping set, a grouping item that is exactly `GROUPING (k)` for that key, because a subtotal row and a NULL group can otherwise tie on every dimension output; otherwise it is `EQRY-04`, checked where QRY-4.6 is checked. |

## SQG-4 Order of checks

| ID | Rule |
|---|---|
| SQG-4.1 | **E1.** E1-4.11 applies with these additions: in its step (2), a `SELECT` item that calls `GROUPING (…)` and also reads a field or an `AGG(…)` term is a construct outside the subset of that item, reported before E1-4.8; in its step (5), the elements of `GROUP BY` are read in text order, each reporting first a construct of SQG-2.5, then each key that names no item (SQG-2.1), in text order; then the bound of SQG-2.4; then the first non-aggregated item that no element lists (E1-4.7); a new step (5a), after step (5), checks each grouping item in `SELECT` order, each `GROUPING (…)` call in text order, its arguments in order (SQG-3.4). `GROUPING (…)` in `WHERE` or `ON` is reported at that clause's step. |
| SQG-4.2 | **E2 and later.** Each Qi (SQG-1.2) is bound, planned and checked as the query it is, grouping sets in their order (SQG-2.3). The first error is reported, as E2-5 orders the errors of one query, for the first Qi that has one: an error that depends on the dimensions of the query (a context or window metric whose dimension is not a key of Si, for example) is reported for that Qi, located at `/sql`, its message naming the grouping set by its keys as the query writes them. An error that does not depend on the keys is the same for every Qi and so is reported for Q1. |

## SQG-5 Planning and optimization

| ID | Rule |
|---|---|
| SQG-5.1 | **Plan.** A query with two or more grouping sets lowers to one `Concatenate` (E4-3.18) whose inputs are the plans of Q1 … Qn in order, each built by E3 and E4 as for the query Qi (E4, SQJ-5), up to and including its `Project` of the `SELECT` items, every key absent from Si projected as NULL of its type and every grouping item as its value for Si. `Sort` and `Limit` (E4-3.9, E4-3.10) apply above the `Concatenate`. A query with one grouping set has no `Concatenate`. |
| SQG-5.2 | **Shared nodes.** The `Scan`, `Join`, row-policy and `Filter` nodes of two inputs that read the same rows are the same node, read by each, so E6 may emit them once (E6-4.12). Each input keeps its own `Deduplicate`, `Aggregate` and `Stitch` nodes, keyed by the keys of its set. |
| SQG-5.3 | **Optimization.** E5 rewrites each input of the `Concatenate` on its own, as it rewrites the plan of Qi: a summary (E5-3.5) may serve one grouping set and not another, because a coarser set may need fewer summary dimensions. E5 never merges two inputs and never reorders them. |

## SQG-6 Outputs and generation

| ID | Rule |
|---|---|
| SQG-6.1 | **Result.** Result columns keep the `SELECT` order (E1-4.3). A key absent from at least one grouping set is `nullable` in `result_schema` (PLN-1), whatever the nullability of its field; a grouping item has the type of its expression (SQG-3.2) and is not nullable when it is a lone `GROUPING (…)` term. Its role in `result_schema` is `metric`, as for any `SELECT` item computed per group over `AGG(…)` terms: PLN-1 has no other role for it, and the column's name and its lineage (SQG-6.3) tell it apart. Output names follow E1-5.1. |
| SQG-6.2 | **Explanation.** The entries of E3, E4 and E5 (PLN-7) are recorded for each Qi, grouping sets in their order; an entry equal to an earlier one in rule, subject, decision and reason is recorded once. |
| SQG-6.3 | **Lineage.** The lineage of a result column (PLN-4.4, PLN-4.5) is the union of its lineage in every Qi, ordered as PLN-4 orders lineage; a grouping item reads no input. |
| SQG-6.4 | **Generation.** A `Concatenate` is generated as the concatenation of the SQL of its inputs in their order (`UNION ALL`, never `UNION`), on DuckDB and on ClickHouse alike; a key projected as NULL carries the type of its item. Its SQL shape is internal and fixed by golden files (E6-4.14); its meaning is SQG-1.2. Values written in the query are bound parameters (E6-4.11), numbered in the order of the generated text (PLN-2). No grouping construct makes a query `E6-01` or `E_UNSUPPORTED_QUERY` on ClickHouse. |
| SQG-6.5 | **Determinism.** The grouping sets, their order and the SQL generated for them are a function of the query text alone (SQG-2.2, SQG-2.3), so the same inputs give the same bytes (PLN-2.4). |

## SQG-7 Conformance cases

| ID | Rule |
|---|---|
| SQG-7.1 | **Cases.** The implementation adds at least these cases, each executed on DuckDB and on ClickHouse (CS-2.3a): `sqg-rollup-total-001` (the total of an average is the average over every row, as suite case `a09`), `sqg-rollup-two-levels-001`, `sqg-cube-001`, `sqg-grouping-sets-empty-set-001`, `sqg-duplicate-sets-001`, `sqg-cross-product-001` (`GROUP BY a, ROLLUP (b, c)`), `sqg-grouping-null-group-001` (a NULL group and a subtotal told apart by `GROUPING`), `sqg-grouping-expression-001` (`CASE WHEN GROUPING (a) = 1 …`), `sqg-grouping-one-set-001` (value 0), `sqg-empty-input-001` (a grand total over no row), `sqg-rollup-join-001` (subtotals over a left join that pads a dimension), `sqg-summary-per-set-001` (a summary serves the coarser set only); and the errors `sqg-too-many-sets-001` (`EQRY-05`), `sqg-nested-rollup-001` (`EQRY-05`), `sqg-key-not-item-001` (`EQRY-05`), `sqg-metric-key-001` (`E_METRIC_IN_DIMENSIONS`), `sqg-grouping-in-where-001` (`EQRY-05`), `sqg-grouping-argument-001` (`EQRY-05`), `sqg-limit-without-grouping-001` (`EQRY-04`), `sqg-set-error-001` (an error of one grouping set only, SQG-4.2). |
| SQG-7.2 | **Apache Ossie suites.** `query/a09_rollup_not_average_of_averages` passes and leaves `expected-failures.yaml`; `query/a08_group_by_all_skips_measures` keeps the result it has. |

## SQG-8 Diagnostics

| Code | Stage | Condition |
|---|---|---|
| `EQRY-05` | E1 (row 1) | A grouping construct outside the subset (SQG-2.5), a key that names no item (SQG-2.1), more than 64 grouping sets (SQG-2.4), `GROUPING (…)` in a position or with arguments SQG-3.4 does not admit |
| `EQRY-04` | Where QRY-4.6 is checked | `LIMIT` whose `order_by` lacks `GROUPING (k)` for a key absent from a grouping set (SQG-3.5) |
| `EQRY-13` | E1 | A grouping item without `AS alias` (SQG-3.2) |
| `EQRY-05` | E2 (row 12b) | Wide-table form: a name repeated in a set, more than 64 sets, more than 31 dimension outputs, or `rankings` with `grouping_sets` (SQG-9.4) |
| `EQRY-10` | E2 (row 12b) | Wide-table form: a set name that matches no dimension output, or several (SQG-9.2) |
| `EQRY-04` | Where QRY-4.6 is checked | Wide-table form: `limit` whose `order_by` lacks the grouping output (SQG-9.8) |
| `E0F-03` to `E0F-09` | E2 (row 12b) | A type error in a grouping item (SQG-3.2) |

No new code and no runtime code: every condition is known before generation (P6).

## SQG-9 Wide-table form

Ceyx (RDM-5.4) and Nucifraga (REQ-2.7, #1017) ask for subtotals in the wide-table form, and
Accipiter uses them to break down a change of a figure. Apache Ossie Layer 3 names grouping sets
as a possible future option and states that branch stitching would include `GROUPING()` in the
key to tell subtotals from NULL groups (Layer 3 appendix A.1). Until Layer 3 defines them, they
are the non-portable extension `grouping_sets` (QRY-4.7, section 4.3), with the meaning,
limits, plan and generation of the SQL form (SQG-1.2, SQG-5, SQG-6). There is no `ROLLUP` or
`CUBE` shorthand: the consumer lists the sets, so the extension has one meaning and one bound.

| ID | Rule |
|---|---|
| SQG-9.1 | **Shape.** From contract version 1.5.0 of `menura.query`, the `data` of the `MENURA` entry (QRY-4) may have `grouping_sets`: `{"sets": [[output, …], …], "output": name}`. `sets` is a non-empty list of sets, each a list of dimension output names of the query, written as an `order_by` `output` (QRY-4.5, QRY-8.2). The empty set is the grand total. `output` is the name of the grouping output (SQG-9.3). An empty `sets`, a missing `output` or another member is `E_INVALID_QUERY` (JSON Schema, E2-5 row 1). |
| SQG-9.2 | **References.** Each name of a set matches a dimension output as an `order_by` `output` does (QRY-8.2, E2-5.5): a name that matches no dimension output, or that two or more outputs have, is `EQRY-10`, located at the name. A name that matches a metric output or a rank output is `EQRY-10` too: a set lists dimensions only. |
| SQG-9.3 | **Grouping output.** The query has one more output, named by `output`, of the logical type `integer`, never NULL, placed after the metric outputs and before any rank output. In a row of grouping set S, its value is that of `GROUPING (d1, …, dn)` (SQG-3.1) over every dimension output of the query, d1 … dn in query order (E2-5.3): bit n − i is set when di is not in S. It is an output name for E2-5.5 (`E_NAME_COLLISION` with any other output, at E2-5 row 9, and under the JSON result binding at row 17a, QRY-8.4), the query `order_by` may name it (QRY-4.5), and its lineage reads no input (SQG-6.3). Its role in `result_schema` is `metric`, as SQG-6.1 states for a grouping item. |
| SQG-9.4 | **Checks.** At E2-5 row 12b, after its `EQRY-03`, the sets are checked in order and the names of each set in order: first `EQRY-10` (SQG-9.2), then a name that the same set lists twice (`EQRY-05`, located at its second occurrence). Then more than 64 sets is `EQRY-05`, located at `sets`, its message giving the number of sets, as in the SQL form (SQG-2.4). Then a query with more than 31 dimension outputs is `EQRY-05`, located at `grouping_sets`, because the grouping output holds one bit per dimension (SQG-3.1). Then a query that also has `rankings` is `EQRY-05`, located at `grouping_sets`. Two equal sets are allowed and give their rows twice, as the SQL form does (`sqg-duplicate-sets-001`). |
| SQG-9.5 | **Meaning.** A query with grouping sets S1 … Sn returns the rows of the wide-table queries Q1 … Qn, concatenated in that order, where Qi is the query with only the dimension outputs of Si, every other dimension output a NULL of its type, and the grouping output its value for Si (SQG-9.3). Each Qi is a wide-table query of its own: its groups are those Layer 3 defines for its dimensions and metrics (Layer 3 section 6.1), and each metric is evaluated from base rows at the grain of Si (S4), never by adding the values of finer sets. So the subtotal of an average is the average over its rows, and a distinct count is never summed. `time_grains`, `date_range`, the filters and `paths` apply to every Qi; `order_by` and `limit` apply to the concatenated rows. |
| SQG-9.6 | **Same rows as the SQL form.** When a wide-table query without `grouping_sets` and a SQL-form query return the same rows (Layer 3 section 4, the Layer 2 lowering), the wide-table query with sets S1 … Sn and the SQL-form query with `GROUP BY GROUPING SETS` over the same keys in the same order return the same rows, the grouping output equal to a grouping item `GROUPING (d1, …, dn)` of the SQL form. |
| SQG-9.7 | **Errors of one set.** Each Qi is bound, planned and checked as the query it is, in the order of the sets, and the first error is reported as SQG-4.2 states, located at `grouping_sets`, its message naming the set by its output names. |
| SQG-9.8 | **Limit.** With `limit`, the `order_by` MUST include every dimension output (QRY-4.6) and the grouping output, because a subtotal row and a NULL group can otherwise tie on every dimension output; otherwise it is `EQRY-04`, checked where QRY-4.6 is checked. |
| SQG-9.9 | **Plan and outputs.** SQG-5 and SQG-6 apply, with the wide-table query in place of the SQL-form query: a query with two or more sets lowers to one `Concatenate` (E4-3.18) of the plans of Q1 … Qn; a query with one set has none, and its grouping output is the constant of that set. A dimension output absent from at least one set is `nullable` in `result_schema` (PLN-1). Values written in the query are bound parameters (E6-4.11). |
| SQG-9.10 | **Cases.** The implementation adds at least these cases, each executed on DuckDB and on ClickHouse (CS-2.3a): `sqg-wt-total-of-average-001`, `sqg-wt-two-levels-001`, `sqg-wt-empty-set-001`, `sqg-wt-null-group-001` (a NULL group and a subtotal told apart by the grouping output), `sqg-wt-distinct-count-001`, `sqg-wt-same-as-sql-001` (the rows of SQG-9.6, against the SQL-form case it names), `sqg-wt-one-set-001`, `sqg-wt-json-binding-001`; and the errors `sqg-wt-too-many-sets-001` (65 sets, `EQRY-05`), `sqg-wt-unknown-output-001` (`EQRY-10`), `sqg-wt-metric-in-set-001` (`EQRY-10`), `sqg-wt-repeated-name-001` (`EQRY-05`), `sqg-wt-with-rankings-001` (`EQRY-05`), `sqg-wt-limit-without-grouping-001` (`EQRY-04`), `sqg-wt-output-collision-001` (`E_NAME_COLLISION`), `sqg-wt-set-error-001` (SQG-9.7). |

# SQL form: nested queries

**Since:** 1.8.0 · **Stages:** E1 to E6 · **Apache Ossie basis:** Layer 2 (`core-spec/relational_semantics.md`
at the tracked commit) sections 6, 7.1 to 7.5, 7.7, 7.8, 8.1 and 13.1, and the window functions of the
expression language, exact semantics

## SQN-1 Purpose

Let a SQL-form query (QRY-5) nest queries as Apache Ossie Layer 2 requires: common table
expressions, derived tables, scalar subqueries, `HAVING`, ordinary aggregate functions, queries
without `AGG(…)`, `DISTINCT`, set operators and window functions. A measure keeps its type and its
row identity through every nested query that carries it, and `AGG(…)` evaluates it where the query
asks, over its own source rows (Layer 2 sections 7.7 and 8.1). Every rule of this chapter applies to
every SQL-form query; a query that uses none of these constructs is compiled exactly as E1-4 and
the [SQL joins chapter](sql-joins.md) state.

| ID | Rule |
|---|---|
| SQN-1.1 | **Scope.** This chapter extends the subset of E1-4 and SQJ-2 with the constructs of SQN-2. These stay `EQRY-05`, naming the construct: `WITH RECURSIVE`; a `WITH` clause anywhere but at the start of the whole query; a column list after a CTE name; `[NOT] IN (subquery)`, `[NOT] EXISTS`, and a comparison with `ANY`, `SOME` or `ALL` over a subquery; a subquery in a position SQN-2.5 does not list; `OFFSET`, `FETCH`, `QUALIFY`, a named `WINDOW` clause, `VALUES`, a table function; a window frame SQN-6.3 does not list; and the forms of SQJ-2.2 other than a join to a derived table. Subtotals (`GROUPING SETS`, `ROLLUP`, `CUBE`, F3) are specified on their own. Apache Ossie does not name `IN (subquery)`, `EXISTS` or `ANY`/`ALL` (Layer 2 section 7.7 names derived tables, scalar subqueries, CTEs and views only), so the compiler does not accept them rather than guess their measure semantics. |
| SQN-1.2 | **Query blocks.** A *block* is one `SELECT` with its `FROM`, `WHERE`, `GROUP BY` and `HAVING` clauses. A *query* is a block, or a set operation over queries (SQN-5), with an optional `ORDER BY` and `LIMIT` that apply to its whole result. The *top-level query* is the query after the `WITH` clause; a CTE body, a derived table and a scalar subquery are *nested queries*. |
| SQN-1.3 | **Aggregated blocks.** A block is *aggregated* when it has `GROUP BY` or `HAVING`, or when a `SELECT` item contains `AGG(…)`, `MEASURE(…)` or an ordinary aggregate function (SQN-4.1) outside a window function's `OVER` clause and outside a scalar subquery (Layer 2 section 7.2). A window aggregate such as `SUM(x) OVER ()` does not make a block aggregated; `SUM(AGG(m)) OVER ()` does, through its `AGG(m)`. Every other block is *unaggregated*. |
| SQN-1.4 | **Columns.** Each `SELECT` item of a block is one column of its result, named as E1-5.1 states. A column is a *measure column* when its item is a bare reference, optionally renamed with `AS`, to a metric exposed on a model relation of the block (QRY-5.2) or to a measure column of a nested relation (Layer 2 section 7.1); it carries that measure unevaluated. Every other column is a *value column*. Only an unaggregated block can have a measure column: in an aggregated block a bare measure is `E_METRIC_IN_DIMENSIONS` (Layer 2 sections 7.2 and R1). A block with at least one measure column is a *pass-through block*; a query with none is a *value query*. |
| SQN-1.5 | **Bounds.** A query has at most 16 levels of nesting (a block inside a nested query inside a block counts one level per nested query) and at most 256 block instances once every CTE reference is counted as a copy of its body, recursively. A query past either bound is `EQRY-05`, located at `/sql`, its message naming the bound; the check runs in E1, at step (1) of E1-4.11, before any other check of the nested queries. Reason: like the expression bound of E0F-2.2, it keeps compile time and memory bounded on hostile input (THR-4.1); 256 copies is the R5 reference query count times 8. |

## SQN-2 Syntax

```
query          := [ WITH cte { , cte } ] query_body [ ORDER BY order_item { , order_item } ] [ LIMIT n ]
cte            := name AS ( query_body [ ORDER BY … ] [ LIMIT n ] )
query_body     := query_term { ( UNION | EXCEPT ) [ ALL | DISTINCT ] query_term }
query_term     := query_primary { INTERSECT [ ALL | DISTINCT ] query_primary }
query_primary  := block | ( query_body [ ORDER BY … ] [ LIMIT n ] )
block          := SELECT [ DISTINCT | ALL ] item { , item } FROM from_clause
                  [ WHERE condition ] [ GROUP BY … ] [ HAVING condition ]
relation       := <model>.<dataset> [ [AS] alias ]          (SQJ-2)
                | <cte name> [ [AS] alias ]
                | ( query_body [ ORDER BY … ] [ LIMIT n ] ) [AS] alias
scalar_subquery := ( query_body )
```

| ID | Rule |
|---|---|
| SQN-2.1 | **CTEs.** Each CTE of the `WITH` clause names a nested query. CTE names compare under the upper-case mapping of E0D-1.1; two equal names are `EQRY-05`. A CTE is in scope in the CTEs after it, in the top-level query and in every nested query of both; a CTE that names itself or a later CTE is `EQRY-05` (`WITH RECURSIVE`, SQN-1.1). A CTE that no query references is still bound and checked (SQN-3.7) but never planned. |
| SQN-2.2 | **Relation names.** A relation of two parts is a model relation (QRY-5.1, SQJ-3.1). A relation of one part names the CTE in scope whose name equals it; one that names no CTE is `E_NAME_NOT_FOUND` (E2-5 row 3), located at `/sql`, with the message an unknown dataset has (PLN-5.2). A relation of three or more parts is `EQRY-05`, as SQJ-2.8 states. This replaces the sentence of SQJ-2.8 and E1-4.11 that makes every relation of one part `EQRY-05`. |
| SQN-2.3 | **Derived tables.** A parenthesized query in `FROM` is a derived table; it MUST have an alias (`EQRY-05` otherwise). A derived table may be the first relation of `FROM` or the relation a join names (SQJ-2), with every join kind of SQJ-2.1. Its exposed name is its alias; that of a CTE reference is its alias, or else the CTE name as written. SQJ-2.3 applies to all exposed names of one `FROM` clause, whatever kind of relation they name. |
| SQN-2.4 | **Columns of a nested relation.** A reference qualified by the exposed name of a derived table or CTE reference, or unqualified in a block without a join (E1-4), names one of its columns by output name, compared as E2-5.5 compares output names. A name that matches no column is `E_NAME_NOT_FOUND` (E2-5 row 3). `SELECT *` and `<name>.*` are allowed only over a derived table or a CTE reference, and expand to its columns in order; over a model relation they are `EQRY-05`, because the authorized fields and measures of a dataset are not part of the query text (PLN-5.2). |
| SQN-2.5 | **Scalar subqueries.** A parenthesized query used as an operand of a scalar expression is a scalar subquery. It is allowed in a `SELECT` item, in `WHERE` and in `HAVING` of a block, and nowhere else (`EQRY-05`: `ON`, `GROUP BY`, `ORDER BY`, a window specification, the argument of an aggregate function or of `AGG(…)`). Its query MUST be one aggregated block without `GROUP BY`, `HAVING`, `DISTINCT`, window function, `ORDER BY` or `LIMIT`, with exactly one `SELECT` item; anything else is `EQRY-05`, naming the construct. Such a block returns exactly one row for each value of its correlation keys (SQN-3.5), so a scalar subquery never returns more than one row and needs no run-time check (P6). |
| SQN-2.6 | **Correlated references.** In a scalar subquery, a reference qualified by an exposed name of the block that contains the subquery, and not by an exposed name of the subquery's own `FROM` (an inner name hides an equal outer one), is an *outer reference*. An outer reference MUST be a field or value-column reference that is one side of a top-level `AND` conjunct `inner = outer` or `outer = inner` of the subquery's `WHERE`, whose other side is a field or value-column reference of the subquery's own relations; such a conjunct is a *correlation*. Any other outer reference, and a reference to a block further out, is `EQRY-05`, located at `/sql`, naming the reference. An unqualified reference never names an outer relation. When the scalar subquery is in a `SELECT` item or in `HAVING` of an aggregated block, each outer reference MUST be a `GROUP BY` entry of that block, written as the entry is written (`EQRY-05` otherwise, as E1-4.7). |
| SQN-2.7 | **ORDER BY and LIMIT of a nested query.** A nested query may have `ORDER BY` and `LIMIT`. `ORDER BY` without `LIMIT` there has no effect on the rows and is checked but not planned. `LIMIT` there requires an `ORDER BY` (`EQRY-04` otherwise); QRY-4.6 does not apply, because E4 completes the order (SQN-4.7). A scalar subquery has neither (SQN-2.5). |
| SQN-2.8 | **Order of E1 checks.** E1-4.11 and SQJ-2.8 apply to each block, with these additions. Step (1) also covers SQN-1.5 first, then the statement-level constructs of SQN-1.1, SQN-2.1, SQN-2.3 and SQN-2.5 in text order of the whole SQL text. Then the blocks are checked one at a time, in text order of their `SELECT` keywords, each through steps (2) to (7) before the next; the `ORDER BY` and `LIMIT` of a query are checked after its last block. Within a block, `HAVING` is checked after `GROUP BY` (a new step (5a)), and a window function is checked in the step of the `SELECT` item that contains it. E1-4.6 no longer applies: a block may have no `AGG(…)` item. |
| SQN-2.9 | **NATURAL between derived relations (1.9.0).** `NATURAL JOIN` (with `INNER`, `LEFT`, `RIGHT` or `FULL`) is admitted when neither side is a relation of the model: each side is a derived table, a CTE reference or a parenthesized join of those (SQN-2.3, SQJ-2.11). Its condition equates every output name the two sides have in common, compared exactly as SQJ-2.9 compares `USING` names, and it then behaves as `USING` over that list (SQJ-2.9); with no common name it is `CROSS JOIN`. The query defines every output of a derived relation, so the condition reads only names the query wrote, never a model field it did not name, and the reason of SQJ-2.12 does not apply. A measure-valued output of either side (SQN-3) in the common list is `EQRY-05`, as a measure used as a join key (Apache Ossie Layer 2, `join_without_measures`). `NATURAL` with a relation of the model on either side stays `EQRY-05` (SQJ-2.12). |

## SQN-3 Binding, measures and nested relations

| ID | Rule |
|---|---|
| SQN-3.1 | **Query order.** The query order (E2-5.3) of a SQL-form query is: the CTEs in text order, each as a query; then the top-level query. The order within a query is: its blocks in text order, then its `ORDER BY` and `LIMIT`. The order within a block is that of SQJ-3.5, with `HAVING` after `GROUP BY`, a derived table taken at its place in `FROM` as a query, and a scalar subquery taken as a query at the place of its opening parenthesis. E2 reports the first failure in this order at each row of E2-5. |
| SQN-3.2 | **Measure propagation.** A measure column of a nested relation carries the measure of the item it was selected from, with its type and its row identity (Layer 2 section 7.7): `AGG(t.c)` of such a column is `AGG(…)` of that metric on the relation it was first selected from, after the substitution of SQN-3.3. A measure column renamed with `AS` is the same measure. `AGG(…)` of a value column of a nested relation is `E_FIELD_IN_METRICS` (E2-5 row 5). A measure column used anywhere but as a bare `SELECT` item of an unaggregated block or as the argument of `AGG(…)` or `MEASURE(…)` is `E_METRIC_IN_DIMENSIONS` (E2-5 row 4), as a bare metric is (Layer 2 R1). |
| SQN-3.3 | **Substitution of pass-through relations.** A pass-through block that is the body of a derived table or of a referenced CTE is compiled by substitution: the block B that reads it as relation `t` is compiled as B with `t` replaced by the `FROM` clause of the pass-through block, the pass-through block's `WHERE` predicate P combined with B's own `WHERE` predicate Q as `P AND Q` (P alone, or Q alone, when one is absent), and each reference to a column of `t` replaced by the item that defines the column (a field expression, or the measure it carries). Substitution runs innermost first, so a chain of pass-through CTEs (Apache Ossie suite case A13) reduces to one block. It changes no result: the rows `t` yields are the rows of its `FROM` that pass P, and each measure keeps the row identities of its own relation (Layer 2 sections 7.7 and 8.1). The relations the substitution brings into B are not exposed names of B's text: B reads them only through `t`, and SQJ-2.4 applies to each block as written. |
| SQN-3.4 | **Where a measure cannot be carried.** These are `EQRY-16`, located at `/sql`, the message naming the measure column and the construct: a measure column in the result of the top-level query, or of any operand of a top-level set operation (Layer 2 section 13.1 leaves this to the engine; the compiler rejects it, because the compiled plan has no unevaluated value to return); a pass-through relation that is not the only relation of the `FROM` clause that reads it (a join to it, or from it, Layer 2 section 7.6 being met for model relations only, SQJ); a pass-through block with `DISTINCT`, or that is an operand of a set operator (Layer 2 section 7.8, which requires the rejection); a pass-through block with a window function, `ORDER BY` or `LIMIT`, whose rows would no longer be those of its `FROM` filtered by a predicate (SQN-3.3). It is checked at E2-5 row 4a, after `E_METRIC_IN_DIMENSIONS`, at the first such column in query order. |
| SQN-3.5 | **Correlation keys.** The *correlation keys* of a scalar subquery are the inner sides of its correlations (SQN-2.6), in text order; an uncorrelated subquery has none. Each correlation conjunct is removed from the subquery's `WHERE` for planning (SQN-4.5) and replaced by the match of the `Lookup` that reads it: an outer value matches the inner rows whose key equals it under `=`, so a NULL on either side matches nothing, as the conjunct would. The other conjuncts stay in the subquery's `WHERE`. |
| SQN-3.6 | **Typing.** A value column has the type of its item. A scalar subquery has the type of its one item; it is nullable. Typing problems are reported with their E0F codes at E2-5 row 12b, located at `/sql`, blocks taken in query order (SQN-3.1). The comparison of `inner = outer` follows E0F-3.1. |
| SQN-3.7 | **Used datasets and authorization.** Every model relation of every block is used (E2-4.1), SQJ-3.2 applying to each block, whether or not the block is planned: a CTE no query references included. A dataset that is unknown or not authorized is `E_NAME_NOT_FOUND`, wherever it is named (PLN-5.2). |
| SQN-3.8 | **Output names.** E2-5.5 applies to the output names of every block, of every query and of every set operation: two equal output names are `E_NAME_COLLISION` (E2-5 row 9), because a reference to either would be ambiguous. The output names of a set operation are those of its first operand (SQN-5.2). |
| SQN-3.9 | **Special metrics.** SQJ-3.4 applies to every block with a join after substitution (SQN-3.3). In a block without a join, every metric that E1-4 accepts is accepted. |

## SQN-4 Blocks, aggregates and planning

| ID | Rule |
|---|---|
| SQN-4.1 | **Ordinary aggregate functions.** In a block, the aggregate functions of the E0F aggregates row (E0F-2.2, with the call forms of E0F-9.4 and `FILTER (WHERE …)`) may be applied to value expressions over fields and value columns of the block's relations, in `SELECT` items, `HAVING` and `ORDER BY`. They have their standard SQL meaning over the rows of the block after its joins and `WHERE`: unlike `AGG(…)`, they are not deduplicated, so a row a join repeats counts once per repetition (Layer 2 section 8.1 applies only to `AGG(…)`; Apache Ossie suite cases B4 to B13 contrast the two). A metric, a measure column, `AGG(…)`, a window function or a scalar subquery inside an ordinary aggregate is `EQRY-05` (a metric or measure column is `E_METRIC_IN_DIMENSIONS`, E2-5 row 4). Their result types are those E0F gives the same call in a metric. |
| SQN-4.2 | **Aggregated block items.** In an aggregated block, a `SELECT` item, a `HAVING` condition and an `ORDER BY` item may combine `GROUP BY` entries, `AGG(…)` and `MEASURE(…)` terms, ordinary aggregates, scalar subqueries, literals and the functions of E0F-10. A field or value-column reference outside an aggregate that is not a `GROUP BY` entry is `EQRY-05` (E1-4.7). This replaces E1-4.8. Without `GROUP BY`, the block is one group and returns one row, or no row when `HAVING` is not TRUE for it. |
| SQN-4.3 | **HAVING.** A boolean condition, evaluated per group after every `AGG(…)` term and ordinary aggregate of the block, keeping the groups for which it is TRUE (Layer 2 section 7.5). An `AGG(…)` term of `HAVING` or `ORDER BY` that no `SELECT` item contains is evaluated like any other, without being returned (Apache Ossie suite case A4). A window function in `HAVING` is `EQRY-05`; a type error is reported as a filter's is (E2-3.6), at E2-5 row 12b. |
| SQN-4.4 | **Unaggregated blocks.** An unaggregated block returns one row for each row of its `FROM` after its joins and `WHERE` (standard SQL; Layer 2 section 3.1). Its value items may read fields and value columns of any of its relations, scalar subqueries and window functions; SQJ-2.6 applies only to aggregated blocks. `GROUP BY ALL` and E1-4.7 do not apply to it, since it has no `GROUP BY`. |
| SQN-4.5 | **Planning a block.** An aggregated block is planned as E4 and SQJ-5 plan a query, its `GROUP BY` entries as dimension keys, with these additions: (1) the ordinary aggregates of the block form one *raw branch*: the same steps (1) to (3) of SQJ-5.1 (or E4-4 without a join), no `Deduplicate`, and an `Aggregate` of the ordinary aggregates by the dimension keys, stitched with the other branches by E4-5; the key branch of SQJ-4.7 is then not needed and not added; (2) `HAVING` is a `Filter` over the stitched rows, after every expression of E4-5.0c; (3) a `WindowFunctions` (SQN-6) follows, then a `Distinct` for `SELECT DISTINCT`, then `Project`, `Sort` and `Limit`. An unaggregated block is planned as steps (1) to (3) of SQJ-5.1, then `WindowFunctions`, `Project`, `Distinct`, `Sort` and `Limit`, without `Deduplicate`, `Aggregate` or `Stitch`. A block with a `GROUP BY` and no aggregate has one key branch (an `Aggregate` with no component by the keys). |
| SQN-4.6 | **Nested relations in a plan.** A value query read as a relation is planned on its own, and its root is read where a `Scan` would be read: as the input of the first relation of `FROM`, or as the right input of a `Join` (E4-3.2, which this extends). Such an input is never a measured instance (it carries no measure, SQN-1.4) and has no row identity of its own; a measured instance of the same block keeps its own identity and deduplication, so a join to a value query that repeats a row never inflates `AGG(…)` (Apache Ossie suite case B19). A CTE read twice is planned twice, once per reference, each copy with its own nodes; E6 may emit a shared definition when the two plans are equal node for node. A pass-through relation is never planned: it was substituted (SQN-3.3). |
| SQN-4.7 | **Order of a nested limit.** For a nested query with `LIMIT`, E4 appends to its `ORDER BY` items, as tie-breakers, every output column of the query that no item lists and whose logical type is not `list`, in column order, `ASC NULLS LAST`. The written items decide the order; the appended ones only make ties deterministic, so the rows the `LIMIT` keeps are the same on every run and every dialect (PLN-2.4). |
| SQN-4.8 | **Scalar subqueries in a plan.** The block of a scalar subquery is planned as an aggregated block whose dimension keys are its correlation keys (SQN-3.5), with no `HAVING`, `WindowFunctions`, `Sort` or `Limit`. Its result is read through a `Lookup` (E4-3.16): for a subquery in `WHERE`, the `result` input of the `Lookup` is the joined rows of the containing block, before its `Filter`, and the mapping matches each correlation's outer side, read from those rows, to its key; for a subquery in a `SELECT` item or `HAVING` of an aggregated block, the `result` input is the stitched rows, and the outer side is the `GROUP BY` entry. A row with no match gets the empty-input value of each component (E4-8.7), so `COUNT` over no row is 0, not NULL (Layer 2 section 8.1). The subquery's one item is then evaluated over the attached components, per row, as E4-5.0c evaluates a `SELECT` expression. An uncorrelated subquery has no keys: its one row is attached to every row. |
| SQN-4.9 | **Order and limit of a query.** The `ORDER BY` of the top-level query follows E1-4 and SQN-4.2; its `LIMIT` follows SQN-4.9a. An `ORDER BY` item of an aggregated block may be any expression SQN-4.2 allows; one of an unaggregated block may read fields of its relations; NULL placement follows E1-4.10. The `ORDER BY` and `LIMIT` of a set operation apply to its result and may name only its output names and positions (`EQRY-05` otherwise, standard SQL). |
| SQN-4.9a | **Order completed for a limit (1.9.0).** When the top-level query has `LIMIT` and its `ORDER BY` does not name every dimension output (an output that is not the value of an aggregate or a measure), the compiler appends each missing dimension output to the `ORDER BY`, in select-list order, ascending with NULLs last, after the items the query wrote. The rows returned are then the same on every run and every engine (P1, determinism), and equal Apache Ossie's whenever the written order has no ties (`query/a04_having_on_unselected_measure`). A query with `LIMIT` and no `ORDER BY` stays `EQRY-04`. QRY-4.6 keeps governing the `limit` of the wide-table form (Layer 3). |
| SQN-4.10 | **Row policies.** Every `Scan` of every block reads V(D) of its dataset (E4-6.5c), at any nesting level, in a CTE body, a derived table or a scalar subquery. For `ESEC-02` and `EQRY-03` (E4-6.9, E4-6.9b), blocks are visited in query order (SQN-3.1), and within a block as SQJ-5.7 or E4-6.9 states; each dataset is visited once per query, at its first place. |

## SQN-5 Set operators and DISTINCT

| ID | Rule |
|---|---|
| SQN-5.1 | **Operators.** `UNION`, `INTERSECT` and `EXCEPT`, each `DISTINCT` (the default) or `ALL`, have the meaning of standard SQL over rows, comparing NULLs as equal: `UNION ALL` appends; `UNION` appends and keeps one row of each set of equal rows; `INTERSECT ALL` keeps min(m, n) copies of a row present m times on the left and n times on the right, and `EXCEPT ALL` max(m − n, 0); the `DISTINCT` forms keep at most one copy. `INTERSECT` binds tighter than `UNION` and `EXCEPT`, which group left to right. |
| SQN-5.2 | **Operands.** The operands of a set operator MUST have the same number of columns, and each pair of columns at the same position the same logical type, or two numeric types, combined as the `CASE` rule of E0F-5a combines them; otherwise `EQRY-17`, located at `/sql`, its message naming the operator and the first column position that fails. It is checked at E2-5 row 12b, after the typing of the operands. The result has the output names of the first operand; a column is nullable when it is nullable in any operand. The output names of the other operands are never used, so an item of an operand after the first needs no `AS` alias: the alias rule of E1 (`EQRY-13`) applies to the items of the first operand only, as in standard SQL. |
| SQN-5.3 | **Measures.** An operand that carries a measure column is `EQRY-16` (SQN-3.4): Apache Ossie requires the rejection (Layer 2 section 7.8). An operand whose measures were evaluated by `AGG(…)` in an aggregated block, or projected away, is a value query and is valid (suite case A12). |
| SQN-5.4 | **DISTINCT.** `SELECT DISTINCT` keeps one row of each set of equal result rows, NULLs compared equal, after `WindowFunctions` and before `ORDER BY` and `LIMIT`. In a pass-through block it is `EQRY-16` (SQN-3.4). `SELECT ALL` is the default and changes nothing. |
| SQN-5.5 | **Plan nodes.** `UNION ALL` is a `Concatenate` node (E4-3.18), each input the root of an operand followed by a `Project` that casts its columns to the result types of SQN-5.2, so that every input has the same output schema; this extends the use of `Concatenate` beyond grouping sets. `UNION`, `INTERSECT` and `EXCEPT`, distinct or `ALL`, are a `SetOperation(kind, all, inputs)` node (E4-3.19) over two inputs cast the same way. Operations are nested as SQN-5.1 groups them, operands in text order. `SELECT DISTINCT` is a `Distinct(input)` node (E4-3.20). |

## SQN-6 Window functions

| ID | Rule |
|---|---|
| SQN-6.1 | **Functions.** A `SELECT` item may contain the window functions the Apache Ossie expression language requires: `ROW_NUMBER`, `RANK`, `DENSE_RANK`, `NTILE(n)`, `PERCENT_RANK`, `CUME_DIST`, `LAG(x[, offset[, default]])`, `LEAD(x[, offset[, default]])`, `FIRST_VALUE(x)`, `LAST_VALUE(x)`, `NTH_VALUE(x, n)`, and `SUM`, `COUNT`, `COUNT(*)`, `AVG`, `MIN` and `MAX` with `OVER`. `n` and `offset` are positive integer literals of at most 2^31 − 1; `default` has the type of `x` under the `CASE` rule. Any other window function, a `DISTINCT`, `FILTER` or `WITHIN GROUP` form with `OVER`, and a window function in another window function are `EQRY-05`. A window function anywhere but in a `SELECT` item is `EQRY-05`, except in `WHERE`, where it stays `E_WINDOW_IN_WHERE` (E2-5 row 7). |
| SQN-6.2 | **Arguments.** In an aggregated block, the arguments, `PARTITION BY` and `ORDER BY` of a window function may read `GROUP BY` entries, `AGG(…)` terms, ordinary aggregates and scalar expressions over them, as SQN-4.2 allows (Apache Ossie suite case A16); in an unaggregated block, fields and value columns of its relations. A bare metric or measure column there is `E_METRIC_IN_DIMENSIONS`. Window functions are evaluated over the rows of the block after `HAVING` and before `DISTINCT`, `ORDER BY` and `LIMIT`, as in standard SQL. |
| SQN-6.3 | **Frames.** A window function's frame is the default of standard SQL (with `ORDER BY`, from the start of the partition to the current row and its peers; without, the whole partition) or one of the frames the expression language lists: `ROWS BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW`, `ROWS BETWEEN n PRECEDING AND CURRENT ROW`, `ROWS BETWEEN n PRECEDING AND n FOLLOWING` (`n` as SQN-6.1), `RANGE BETWEEN UNBOUNDED PRECEDING AND CURRENT ROW`. A frame on a ranking function, `LAG` or `LEAD` is `EQRY-05`. |
| SQN-6.4 | **Order and NULLs.** A window `ORDER BY` item without `NULLS FIRST` or `NULLS LAST` sorts NULL as the largest value, as E1-4.10 states and the expression language requires; E6 always writes the placement. Rows tied in a window's `ORDER BY` are in undefined order for `ROW_NUMBER`, `NTILE`, the offset functions and `ROWS` frames: the compiler adds no tie-breaker, as standard SQL adds none (E4-9.2). |
| SQN-6.5 | **Types.** `ROW_NUMBER`, `RANK`, `DENSE_RANK`, `NTILE` and `COUNT` return a signed 64-bit integer; `PERCENT_RANK` and `CUME_DIST` a 64-bit float; the offset and value functions the type of `x`, nullable; `SUM`, `AVG`, `MIN` and `MAX` the type E0F gives the same aggregate, nullable. |
| SQN-6.6 | **Plan node.** The window functions of a block are one `WindowFunctions(input, functions)` node (E4-3.21), each function with its partition, order and frame, its outputs read by the `Project` that follows. |

## SQN-7 Optimization, generation and outputs

| ID | Rule |
|---|---|
| SQN-7.1 | **Optimization.** E5 rewrites each block's branches as it rewrites a query's (E5-3, SQJ-7), block by block in query order, and never moves a node across a block boundary: no `Filter`, `Join` or `Aggregate` moves into or out of a nested query, a `SetOperation`, a `Distinct`, a `WindowFunctions` or a `Lookup` input. A raw branch (SQN-4.5) has no `Deduplicate` and is never given a summary (E5-3.5), because a summary row stands for several base rows that an ordinary aggregate counts one by one. |
| SQN-7.2 | **Generation.** Each block is generated as one `SELECT`, nested queries as derived tables or as CTEs of the generated text; the shape is internal and fixed by golden files (E6-4.14). Every value written in the query, at any level, is a bound parameter (E6-4.11), numbered in text order of the generated SQL. A `Lookup` of SQN-4.8 is generated as a left join on the correlation keys with the empty-input values of E4-8.7, never as a correlated subquery, so neither dialect needs correlated execution. |
| SQN-7.3 | **ClickHouse.** The constructs of this chapter run on ClickHouse with the settings of E6-7.8. Equal output names follow E6-7.17 for the top-level query. A construct this chapter admits that the pinned release (E6-7.10) cannot execute with the result this chapter defines (a set operator form, a window function or frame, NULL placement in a window) is a specification defect (`spec-defect`, WF-6.5), never an implementer's choice: it is either fixed in the generator or declined by a rule added here, with `E_UNSUPPORTED_QUERY` and its location, before the implementation merges. |
| SQN-7.4 | **Explanation.** A subject inside a nested query has the kind of SQJ-6.1 or E2, prefixed by the path of nested queries that contains it: `cte:<name>/`, `derived:<alias>/` and `subquery:<n>/`, `n` counting the scalar subqueries of the containing block from 1 in text order. E2 records one `SQN-3.3` entry per substituted pass-through relation, subject its exposed name, `decision` `substituted`; E4 records one `SQN-4.8` entry per scalar subquery, `decision` `lookup` with its correlation keys named, never their values (PLN-4.2). |
| SQN-7.5 | **Lineage.** A result column's `model_inputs` and `physical_inputs` (PLN-4.4, PLN-4.5) include those of every nested query it reads: through a column of a derived table or CTE, through a scalar subquery it contains, and through the `WHERE` of its block, a scalar subquery in it included. A column of a set operation reads the columns at its position in every operand. `security_policies` (PLN-4.7) list the policies of every `Scan` behind the column, at every level. |
| SQN-7.6 | **Result.** The result columns are those of the top-level query in `SELECT` order (E1-4.3), or of the first operand of a top-level set operation. Nullability follows SQJ-6.3, SQN-3.6, SQN-5.2 and SQN-6.5; an ordinary aggregate is nullable except `COUNT`. |

## SQN-8 Conformance cases

Each case is written as CS-2 states and runs on DuckDB and ClickHouse (CS-2.3a). The Apache Ossie
suite cases `query/a04_having_on_unselected_measure`, `a10_cte_passes_measures_through`,
`a11_agg_in_where_subquery`, `a12_aggregate_over_agg_values`, `a13_nested_ctes_pass_measures_through`,
`a14_agg_in_correlated_subquery`, `a16_filtered_window_total`, `b03_top_n_join_as_filter`,
`b19_nonunique_filter_no_fan_out`, `b20_having_on_one_side_measure`, `commission_percentiles`,
`date_time_construction`, `dayofweek_iso`, `decimal_division`, `greatest_least_null`,
`integer_true_division`, `is_distinct_from`, `lag_lead`, `numeric_semantics`, `ranking`,
`sample_population`, `starts_with_ends_with` and `trim_spaces` pass, and leave
`conformance/ossie/expected-failures.yaml`, except a case that fails for a reason outside this
chapter, which keeps its entry with that reason.

| Case | Rules | Asserts |
|---|---|---|
| `sqn-cte-001` | SQN-2.1, SQN-3.2, SQN-3.3 | A CTE renames two measures and filters; the outer `AGG(…)` gives the rows of suite case A10 |
| `sqn-cte-002` | SQN-3.3 | Three chained CTEs, the last `SELECT *`, give the result of `sqn-cte-001` (A13) |
| `sqn-cte-003` | SQN-2.1, SQN-4.6 | A value CTE read twice, by two joined references with different aliases |
| `sqn-cte-004` | SQN-2.1, SQN-3.7 | An unreferenced CTE over an unauthorized dataset: `E_NAME_NOT_FOUND` |
| `sqn-cte-005` | SQN-2.1 | Two CTEs with equal names under E0D-1.1: `EQRY-05` |
| `sqn-cte-006` | SQN-1.1, SQN-2.1 | A CTE that names itself: `EQRY-05` |
| `sqn-name-001` | SQN-2.2 | A one-part relation that names no CTE: `E_NAME_NOT_FOUND` |
| `sqn-derived-001` | SQN-2.3, SQN-4.6 | Join to a top-N derived table ordered by `AGG(…)` (B3) |
| `sqn-derived-002` | SQN-4.6 | Join to a derived table that repeats a key; `AGG(…)` not inflated (B19) |
| `sqn-derived-003` | SQN-2.3 | A derived table without alias: `EQRY-05` |
| `sqn-derived-004` | SQN-2.4 | `SELECT *` over a model relation: `EQRY-05` |
| `sqn-limit-001` | SQN-2.7, SQN-4.7 | A nested `LIMIT` over tied rows keeps the same rows on both dialects |
| `sqn-limit-002` | SQN-2.7 | A nested `LIMIT` without `ORDER BY`: `EQRY-04` |
| `sqn-measure-001` | SQN-3.4 | A measure column in the top-level result: `EQRY-16` |
| `sqn-measure-002` | SQN-3.4 | A pass-through derived table joined to a model relation: `EQRY-16` |
| `sqn-measure-003` | SQN-3.4, SQN-5.3 | `UNION` of two pass-through blocks: `EQRY-16` |
| `sqn-measure-004` | SQN-3.4, SQN-5.4 | `SELECT DISTINCT` in a pass-through CTE: `EQRY-16` |
| `sqn-measure-005` | SQN-3.2 | `AGG(…)` of a value column of a derived table: `E_FIELD_IN_METRICS` |
| `sqn-measure-006` | SQN-3.2 | A measure column in `WHERE` of the outer block: `E_METRIC_IN_DIMENSIONS` |
| `sqn-scalar-001` | SQN-2.5, SQN-4.8 | Uncorrelated `AGG(…)` subquery in `WHERE` (A11) |
| `sqn-scalar-002` | SQN-2.6, SQN-3.5, SQN-4.8 | Correlated `AGG(…)` subquery in `WHERE` (A14) |
| `sqn-scalar-003` | SQN-4.8 | Correlated `COUNT` subquery in `SELECT` with a key that matches no row: 0, not NULL |
| `sqn-scalar-004` | SQN-2.5 | A scalar subquery with `GROUP BY`: `EQRY-05` |
| `sqn-scalar-005` | SQN-2.6 | An outer reference outside an equality conjunct: `EQRY-05` |
| `sqn-scalar-006` | SQN-2.6 | A correlated subquery in `SELECT` whose outer field is not a `GROUP BY` entry: `EQRY-05` |
| `sqn-scalar-007` | SQN-1.1 | `IN (subquery)` and `EXISTS`: `EQRY-05` |
| `sqn-having-001` | SQN-4.3 | `HAVING` on an unselected measure, ordered by `AGG(…)`, with `LIMIT` (A4) |
| `sqn-having-002` | SQN-4.3, SQN-4.2 | `HAVING` on a fanned-out one-side measure after a join (B20) |
| `sqn-having-003` | SQN-4.2, SQN-4.3 | `HAVING` without `GROUP BY` that removes the only group: no row |
| `sqn-having-004` | SQN-3.2, SQN-4.3 | A bare metric in `HAVING`: `E_METRIC_IN_DIMENSIONS` |
| `sqn-raw-001` | SQN-4.1, SQN-4.5 | Ordinary aggregates beside `AGG(…)` over a join that repeats rows: the raw aggregate counts the repetitions, `AGG(…)` does not |
| `sqn-raw-002` | SQN-4.1 | `MEDIAN` and `PERCENTILE_CONT … WITHIN GROUP` over a field, no `GROUP BY` (commission_percentiles) |
| `sqn-raw-003` | SQN-4.1 | `AGG(…)` inside `SUM(…)` without `OVER`: `EQRY-05` |
| `sqn-plain-001` | SQN-4.4 | A query without aggregation over a join, returning one row per joined row |
| `sqn-plain-002` | SQN-4.5 | `GROUP BY` with no aggregate returns the distinct keys |
| `sqn-set-001` | SQN-5.1, SQN-5.3 | `UNION ALL` of an aggregated derived table and an aggregated block (A12) |
| `sqn-set-002` | SQN-5.1 | `INTERSECT ALL` and `EXCEPT ALL` with repeated rows and NULLs |
| `sqn-set-003` | SQN-5.1 | `UNION` versus `UNION ALL` precedence with `INTERSECT` |
| `sqn-set-004` | SQN-5.2 | Operands with different column counts: `EQRY-17` |
| `sqn-set-005` | SQN-5.2 | `integer` and `decimal` columns combined; `text` and `date`: `EQRY-17` |
| `sqn-set-006` | SQN-5.2 | A second operand whose items have no alias compiles; the first operand's names are the result's (Apache Ossie suite case A12) |
| `sqn-distinct-001` | SQN-5.4 | `SELECT DISTINCT` over values with NULLs |
| `sqn-window-001` | SQN-6.1, SQN-6.2 | `SUM(AGG(…)) OVER ()` beside a correlated subquery (A16) |
| `sqn-window-002` | SQN-6.1, SQN-6.4 | `RANK` and `DENSE_RANK` with NULL ordering defaults (ranking) |
| `sqn-window-003` | SQN-6.1 | `LAG` and `LEAD` with offset and default (lag_lead) |
| `sqn-window-004` | SQN-6.3 | Each frame of SQN-6.3, and an unlisted frame: `EQRY-05` |
| `sqn-window-005` | SQN-6.1 | A window function in `HAVING`: `EQRY-05` |
| `sqn-bound-001` | SQN-1.5 | 17 levels of nesting, and 257 CTE copies: `EQRY-05` |
| `sqn-order-001` | SQN-2.8, SQN-3.1 | A query with an E1 error in a CTE and in the top-level query reports the CTE's; with an E2 error in each, the CTE's |
| `sqn-security-001` | SQN-4.10, SQN-3.7 | A row policy applies inside a CTE, a derived table and a scalar subquery |
| `sqn-collision-001` | SQN-3.8 | Two equal output names in a derived table: `E_NAME_COLLISION` |

Rust tests named after their rule IDs (CS-2.6a) cover what cases do not compare: the explanation
entries of SQN-7.4, the lineage of SQN-7.5, the absence of node motion across blocks (SQN-7.1),
the shared definition of equal CTE copies (SQN-4.6), and the parameter order of SQN-7.2.

## SQN-9 Diagnostics

| Code | Stage | Condition |
|---|---|---|
| `EQRY-05` | E1 (row 1) | A construct of SQN-1.1; the bounds of SQN-1.5; equal or recursive CTE names (SQN-2.1); a derived table without alias (SQN-2.3); `*` over a model relation (SQN-2.4); a scalar subquery out of place or of another shape (SQN-2.5); an outer reference other than a correlation, or not a `GROUP BY` entry where one is required (SQN-2.6); a field outside an aggregate that is not a `GROUP BY` entry (SQN-4.2); an aggregate or window function out of place (SQN-4.1, SQN-4.3, SQN-6.1, SQN-6.3); a set operation's `ORDER BY` that names no output (SQN-4.9) |
| `EQRY-04` | E1 (row 1) | A nested `LIMIT` without `ORDER BY` (SQN-2.7) |
| `E_NAME_NOT_FOUND` | E2 (row 3) | A one-part relation that names no CTE (SQN-2.2); a column a nested relation does not have (SQN-2.4) |
| `E_METRIC_IN_DIMENSIONS` | E2 (row 4) | A measure column or metric used as a value (SQN-3.2, SQN-4.1, SQN-6.2) |
| `EQRY-16` | E2 (row 4a, after `E_METRIC_IN_DIMENSIONS`) | An unevaluated measure where it cannot be carried (SQN-3.4, SQN-5.3, SQN-5.4) |
| `E_FIELD_IN_METRICS` | E2 (row 5) | `AGG(…)` of a value column of a nested relation (SQN-3.2) |
| `E_NAME_COLLISION` | E2 (row 9) | Two equal output names in any block, query or set operation (SQN-3.8) |
| `E0F-03` to `E0F-09` | E2 (row 12b) | A type error in a nested query, `HAVING`, a scalar subquery or a window function (SQN-3.6, SQN-4.3) |
| `EQRY-17` | E2 (row 12b, after typing) | Set operator operands with different column counts or incompatible column types (SQN-5.2) |

No new runtime code: every condition is known before generation (P6).

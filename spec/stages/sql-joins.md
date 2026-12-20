# SQL form: joins

**Since:** 1.6.0 · **Stages:** E1 to E6 · **Apache Ossie basis:** Layer 2 sections 7.6, 8.1,
8.3, 9 and 11.3, exact semantics

## SQJ-1 Purpose

Let a SQL-form query (QRY-5) join model relations with standard SQL joins and evaluate each
`AGG(…)` without duplication, as Apache Ossie Layer 2 defines: every measure is evaluated over
its own source rows, whatever the join kinds, conditions and cardinalities (Layer 2 section 8.3,
G2). The joins lower to the plan nodes of E4 (P5); this chapter adds no node. Every rule of this
chapter applies only to a SQL-form query whose `FROM` clause has at least one join (a *query with
a join*); a SQL-form query without a join is compiled exactly as E1-4 states.

| ID | Rule |
|---|---|
| SQJ-1.1 | **Scope.** This chapter extends the subset of E1-4 with joins. Everything E1-4 does not admit and this chapter does not add stays `EQRY-05`: `WITH`, subqueries and derived tables, `HAVING`, set operators, `DISTINCT`, window functions and queries without `AGG(…)` (F28, 1.8.0). |
| SQJ-1.2 | **Ordinary SQL.** A join means what standard SQL says it means: which rows it pairs, keeps, removes or pads is decided by its kind and its `ON` condition only, never by a model relationship. Only the evaluation of `AGG(…)` differs from a raw aggregate (Layer 2 section 7.6). |
| SQJ-1.3 | **One plan.** A query with a join lowers to branches of `Scan`, `Join`, `Filter`, `Deduplicate` and `Aggregate` nodes combined by `Stitch` (E4-3, E4-5), as wide-table queries do. |

## SQJ-2 Syntax

```
from_clause := relation { join }
relation    := <model>.<dataset> [ [AS] alias ]
join        := join_kind relation ON condition
             | CROSS JOIN relation
join_kind   := [INNER] JOIN | LEFT [OUTER] JOIN | RIGHT [OUTER] JOIN | FULL [OUTER] JOIN
```

| ID | Rule |
|---|---|
| SQJ-2.1 | **Join kinds.** `JOIN` and `INNER JOIN` are inner joins; `LEFT`, `RIGHT` and `FULL` joins, with or without `OUTER`, are outer joins; `CROSS JOIN` pairs every row with every row and has no `ON`. Joins are read left to right: each join combines the rows of every relation before it with the relation it names. |
| SQJ-2.2 | **Outside the subset.** These are `EQRY-05`, naming the construct: `USING`, `NATURAL`, relations separated by commas, a parenthesized join, `LATERAL`, any other join keyword (`SEMI`, `ANTI`, `ASOF`, `POSITIONAL`), a join to anything other than a relation of SQJ-2 (a derived table, a function, a subquery), a join other than `CROSS JOIN` without `ON`, and `CROSS JOIN` with `ON`. |
| SQJ-2.3 | **Exposed names.** The exposed name of a relation is its alias, or else the dataset part as written. Exposed names are compared after the upper-case mapping of E0D-1.1, whether they are delimited or not, as E2-5.5 compares output names. Two relations of `FROM` whose exposed names are equal are `EQRY-05`, so a dataset joined to itself needs an alias on at least one side. |
| SQJ-2.4 | **Qualified references.** In a query with a join, every field and metric reference, in `SELECT`, `ON`, `WHERE`, `GROUP BY`, `ORDER BY` and inside `AGG(…)`, MUST be qualified by an exposed name: `<name>.<field>`, `AGG(<name>.<metric>)`. An unqualified reference, and a reference of more than two parts (`m.emp.ename`), are `EQRY-05`. Output names and positions in `GROUP BY` and `ORDER BY` are not references. A qualifier names the relation whose exposed name it equals (SQJ-2.3); the dataset name of a relation that has an alias is not a qualifier and names no relation (`E_NAME_NOT_FOUND`, E2-5 row 3), as in standard SQL. |
| SQJ-2.5 | **ON condition.** A boolean expression of the E0F-2 language, as `WHERE` admits (E1-4), over fields of the relation the join names and of the relations before it. It need not read the relation the join names, and may read no field (`ON TRUE`): it then pairs rows as standard SQL does (SQJ-1.2). `AGG(…)`, `MEASURE(…)`, another aggregate function, a window function or `USER_ATTRIBUTE` in `ON` is `EQRY-05`. A reference to a relation that comes after the join is `E_NAME_NOT_FOUND` (E2-5 row 3), because that relation is not in scope. Type errors are those of a filter, with the same codes (E2-3.6), located at `/sql`. |
| SQJ-2.6 | **Dimension items.** A non-aggregated `SELECT` item reads fields of exactly one relation (E2-3.3); one that reads fields of two relations is `EQRY-05`. For this check, a qualifier that names no relation (SQJ-2.4) reads no relation: such a reference is reported in E2 (`E_NAME_NOT_FOUND`, SQJ-3.1). A non-aggregated item that reads no field is treated as E1-4 treats it in a query without a join. A scalar expression over `AGG(…)` terms may combine terms of several relations (E1-4.2). |
| SQJ-2.7 | **WHERE.** `WHERE` may read fields of several relations: it is one predicate over the joined rows (SQJ-5.1). `E_CROSS_DATASET_FILTER` (E2-5 row 8) never applies to the SQL form. |
| SQJ-2.8 | **Order of E1 checks.** E1-4.11 applies with these additions: in its step (1), the constructs of SQJ-2.2 and the second of two equal exposed names (SQJ-2.3) are statement-level constructs, in text order; a new step (3a), between steps (3) and (4), checks each `ON` condition in text order (SQJ-2.5); an unqualified reference or a reference of more than two parts (SQJ-2.4) and an item that reads two relations (SQJ-2.6) are constructs outside the subset of the clause that contains them, reported at that clause's step, and for a `SELECT` item before E1-4.8 and `EQRY-13`. Each relation of `FROM` that does not have exactly two parts is `EQRY-05`. |

## SQJ-3 Binding and authorization

| ID | Rule |
|---|---|
| SQJ-3.1 | **Relations.** Each relation of `FROM` resolves as E1-4.9 states for the `FROM` relation: a `<model>` that is not the model name, an unknown dataset, an unauthorized dataset (E2-4.4) and a summary dataset (E2-4.6) are `E_NAME_NOT_FOUND`, located at `/sql`, with the same message for an unknown and an unauthorized dataset (PLN-5.2). For `alternatives` (PLN-5.4), a column is qualified by the dataset of the relation its qualifier names; a relation of `FROM` and a qualifier that names no relation get none. |
| SQJ-3.2 | **Used datasets.** The dataset of every relation of `FROM` is used (E2-4.1), whether or not the query reads one of its fields, and MUST be authorized by its `access` rule. Every field an `ON` condition names is authorized as any field the query names (E2-4.2). |
| SQJ-3.3 | **Lookup by position.** E1-4.9 applies to each relation: `AGG(<name>.<x>)` names a metric exposed on the dataset of relation `<name>` (QRY-5.2); every other position names a field of that dataset. A metric named in `ON` without `AGG(…)`, where no field of that name exists or is authorized, is therefore `E_METRIC_IN_DIMENSIONS` (E2-5 row 4): Layer 2 forbids joining on a measure (section 7.6). |
| SQJ-3.4 | **Plans not defined over joins.** In a query with a join, `AGG(…)` of a metric that is semi-additive (ADD), a context metric (CTX), a window metric (WIN), or a metric that reads one of them through `AGG(…)`, derived `inputs` or a context `base`, recursively (as E2-5.4 reads metrics), is `EQRY-15`, located at `/sql`, its message naming the `SELECT` item and the metric. It is checked at E2-5 row 12b, after `EQRY-14`, at the first such `AGG(…)` in query order. The same metric is accepted in a query without a join. |
| SQJ-3.5 | **Query order.** The query order of a query with a join (E2-5.3) is: the relations of `FROM` in text order, each joined relation followed by its `ON` condition, then the clauses in the order of the E1-4 table. |

## SQJ-4 Join instances and branches

| ID | Rule |
|---|---|
| SQJ-4.1 | **No path resolution.** Each relation of `FROM` is one join instance (E3-4.2a), identified by its position in `FROM`; the join tree is the `FROM` clause as written. E3-3, E3-5 and E2-5 rows 13 to 17 never apply to a query with a join. |
| SQJ-4.2 | **Followed relationships.** A join *follows* a usable, authorized relationship R (E2-4.8) that is not temporal when, among the top-level `AND` conjuncts of its `ON` condition, there is, for every column pair (f, t) of R's `from_columns` and `to_columns`, a conjunct `a.f = b.t` or `b.t = a.f`, where one of `a` and `b` is the joined relation and the other is one earlier relation, the same for every pair, and `a`'s dataset is R's `from` and `b`'s dataset is R's `to`; names compare under E0D-1.1. The direction is read from the roles, never from the datasets alone, so a self-relationship (E0E-3.5) has one: the join follows R *toward the one side* when the joined relation is `b` and R has an edge from `from` to `to` (E0E-2.2), or the joined relation is `a` and R has an edge from `to` to `from` (OSS-5.3), and *toward the many side* otherwise. The join follows R *forward* when the joined relation is `b`, `a` is a relation that is not paddable (SQJ-4.6), and R has an edge from `from` to `to`: each row of `a` then matches at most one row of `b` when R has `key_uniqueness` evidence (CAT-7.3), and at least one when R has `orphan_keys` evidence. `from`, `to` and the edges are those of the internal model (E0E-2.2), where a relationship written as `OneToMany` is stored with its many side as `from` (OSS-5.3); the cardinality as written plays no further part, so such a relationship is followed forward exactly when the stored one is. A join may follow no relationship, or several (relationships over the same columns, Layer 2 section 11.3); neither is an error. Following a relationship never changes a result (SQJ-1.2): it is used only by the explanation (SQJ-6.1), lineage (SQJ-6.2) and E5 (SQJ-7). |
| SQJ-4.3 | **Branches.** A relation named in at least one `AGG(…)` or `MEASURE(…)` term is a *measured instance*. Each measured instance has one branch, whose components are the components of every metric read through that instance (QRY-5.2: all of them have its dataset as home dataset). A dataset joined twice is two instances and has two branches (Layer 2 section 8.1, self-joins). |
| SQJ-4.4 | **Branch join tree.** The join tree of every branch is the whole `FROM` clause, with every join's kind and `ON` condition, whichever instances its components and the dimensions read. |
| SQJ-4.5 | **Branch order.** Branches are ordered by the position of their measured instance in `FROM`; the key branch (SQJ-4.7) comes last. This replaces E3-4.3 for a query with a join. |
| SQJ-4.6 | **Padded instances.** An instance is *padded* by a join when the join can add rows in which every field of the instance is NULL: a `LEFT JOIN` pads the relation it names, a `RIGHT JOIN` pads every relation before it, a `FULL JOIN` pads both, and inner and cross joins pad none. An instance padded by at least one join is *paddable*. This is decided from the query text alone. |
| SQJ-4.7 | **Key branch.** When the query has dimensions and every measured instance is paddable, E3 adds one key branch: no components, the same join tree, aggregated by the dimension keys. It supplies every group of the joined rows, so a group whose rows are padded for every measured instance is kept (Layer 2 section 8.1). Otherwise no key branch is added. |

## SQJ-5 Planning

| ID | Rule |
|---|---|
| SQJ-5.1 | **Branch plan.** Each branch is, in order: (1) a `Scan` of each relation of `FROM`, in text order, each reading the visible rows of its dataset (E4-4.0b, E4-6.5c); (2) one `Join` per join, in text order, whose left input is the result of the relations before it and whose right input is the `Scan` of the relation it names, with the join's kind (SQJ-5.3), its `ON` condition and the relationships it follows (SQJ-4.2); (3) a `Filter` with the `WHERE` predicate (E4-4.0d); (4) for a measured instance, `Deduplicate(group, identity)` (E4-4.0e, E4-4.0f), whose `identity` is synthesized over the `Scan` of the measured instance, and then the `Aggregate` of its components; for the key branch, an `Aggregate` by the dimension keys with no component. Steps (1) to (3) are the same node for every branch of the query, read by each, so E6 emits them once (E6-4.12); each measured instance has its own identity column. |
| SQJ-5.2 | **Padded rows.** A row whose identity is NULL derives from no source row of the measured instance (Layer 2 section 8.1): `Deduplicate` removes it (E4-3.5), so it never reaches the instance's components. It still counts for the groups through the other branches and the key branch. |
| SQJ-5.3 | **Kinds.** `Join.kind` is `inner`, `left`, `right`, `full` or `cross`, as the query writes it, with the meaning of standard SQL; `cross` has no condition. No stage changes it, except E5-3.3 under SQJ-7.3. |
| SQJ-5.4 | **Stitch.** Branches are stitched by the dimension keys as E4-5 states: the keys are the tuples present in at least one branch (E4-5.0a), a branch without a row for a key gives the empty-input value of each component (E4-5.0b, Layer 2 section 8.1), and metric and `SELECT` expressions are evaluated after stitching (E4-5.0c, E1-4.2). Without dimensions, each branch has one row and the result has one row (E4-5.2). |
| SQJ-5.5 | **NULL groups.** A dimension read from a padded instance is NULL in the rows that pad it, and its NULL group is kept (E4-4.1). Rows an inner join removes form no group. So the join kind the query writes decides whether unmatched rows appear, as Layer 2 sections 10.2 and A.6 state. |
| SQJ-5.6 | **Wide-table equivalence.** Consider a query whose only measured instance is the `FROM` relation, whose joins are all `LEFT JOIN`s that each follow forward (SQJ-4.2) a relationship that is not a self-relationship (E0E-3.5), with no other conjunct in their `ON`, in which every joined relation is read by a dimension, by `WHERE`, or by the `ON` condition of a later join, and in which every top-level `AND` conjunct of `WHERE` reads fields of one relation (otherwise the wide-table query is `E_CROSS_DATASET_FILTER`). It lowers to the plan E3 and E4 build for the wide-table query with the same dimensions, metrics and filter, with a `paths` entry wherever that query needs one (E3-3.2), where each joined relation is the join instance at the end of its path: the same nodes, kinds, conditions and order; only origins and instance names differ, and the result rows are the same (P5, Apache Ossie Layer 3 section 4). |
| SQJ-5.7 | **Row policies.** Every `Scan` reads V(D) of its dataset (E4-6.5c), whatever its position and its join kind, and whether its join follows a relationship toward the one side, toward the many side or none. For `ESEC-02` and `EQRY-03` (E4-6.9, E4-6.9b), branches are visited in branch order (SQJ-4.5); within a branch, the measured instance's dataset (for the key branch, the `FROM` relation's dataset) followed by the datasets whose policies take part in its V(D), then every other relation of `FROM` in text order, each followed likewise by the datasets whose policies take part in its V(D); the datasets of each V(D) are ordered as E4-6.9 orders them from that relation's dataset, and each dataset is visited once per query, at its first place in this order. |

## SQJ-6 Outputs

| ID | Rule |
|---|---|
| SQJ-6.1 | **Explanation.** In a query with a join, a subject that names a relation of `FROM` has the kind `relation:<name>`, the exposed name as the query writes it (PLN-7.2). E3 records one `SQJ-4.2` entry per join, in text order, subject the joined relation: `decision` is `inner join`, `left join`, `right join`, `full join` or `cross join`; `reason` names the relationships it follows, each with its direction (SQJ-4.2), or states that it follows none, names the relations it pads (SQJ-4.6), and never quotes the `ON` condition or its literals (PLN-4.2). In E4, the `E4-4.0e` entry of a branch has the subject of its measured instance; an `E4-4.1` entry is recorded once per query for each paddable instance (SQJ-4.6) that a dimension reads, not once per branch, subject that instance, in text order; one `SQJ-4.7` entry, subject the `FROM` relation, `decision` `adds group keys`, is recorded when a key branch is added. In E5, a rewrite of a `Join` (E5-3.1, E5-3.3) has the subject of the relation the `Join` names, and a rewrite of a branch (E5-3.2, E5-3.4, E5-3.6) the subject of its measured instance (for E5-3.4, of the first merged branch); joins are taken in text order where E5-3.8 says path order. |
| SQJ-6.2 | **Lineage.** Every join can remove or pad the rows of every branch, so the `model_inputs` of every result column (PLN-4.4) include every relationship followed by a `Join` of the branches behind the column (PLN-4.8). `physical_inputs` include the columns of every `ON` condition (PLN-4.5, `Join` conditions). |
| SQJ-6.3 | **Result.** Result columns keep the `SELECT` order (E1-4.3); a dimension's output name follows E1-5.1, without its qualifier. A dimension read from a paddable instance (SQJ-4.6) is `nullable` in `result_schema` (PLN-1), whatever the nullability of its field. The nullability of an expression dimension is computed with every field of a paddable instance read as nullable. |

## SQJ-7 Optimization

| ID | Rule |
|---|---|
| SQJ-7.1 | **Unused joins (E5-3.1).** Only a `left` join can be removed, when the relation it names is not a measured instance and no column of it is read by a dimension, a later `ON` condition, `WHERE` or an identity. Inner, right, full and cross joins remove or pad rows, and are never removed. |
| SQJ-7.2 | **Deduplication (E5-3.2).** The `Deduplicate` of a branch is removed only when its measured instance X is not paddable and every `Join` follows a relationship with `key_uniqueness` evidence (CAT-7.3) such that X's rows are never repeated: for a join whose left input contains X, a relationship it follows forward (SQJ-4.2); for the join that names X, which MUST then be the first join, a relationship it follows whose `a` is X and whose `b` is the `FROM` relation, with an edge from `from` to `to` (E0E-2.2), as E5-3.2a reads it. Extra `ON` conjuncts only remove matches and do not prevent the removal. |
| SQJ-7.3 | **Inner joins (E5-3.3).** A `left` join may become `inner` only when it follows a relationship forward (SQJ-4.2), its `ON` has no other conjunct, and the evidence of E5-3.3 and conditions (1) and (3) of E5-3.3a hold, condition (2) being replaced by `a` not being paddable, which forward already requires. |
| SQJ-7.4 | **Merged scans (E5-3.4).** Branches of a query with a join are identical except for their identity and components; after SQJ-7.2 has removed their `Deduplicate` nodes, E5-3.4 may merge them. |
| SQJ-7.5 | **Summaries (E5-3.5).** A branch of a query with a join is considered for a summary only when, after E5-3.1 to E5-3.4, it has no `Deduplicate`, its measured instance is the `FROM` relation, and every remaining `Join` is `left` or `inner` and follows a relationship forward (SQJ-4.2) with no other conjunct in its `ON`. A key branch never uses a summary. |
| SQJ-7.6 | **Considered rewrites (E5-3.8).** In a query with a join, the structural precondition of each rewrite is: for E5-3.1, the `Join` is `left` and unused as SQJ-7.1 states, never rejected, and an unused join of another kind is not recorded; for E5-3.2, the branch has a `Deduplicate`; for E5-3.3, the `Join` is `left`, follows a relationship forward with no other conjunct in its `ON`, and conditions (1) and (3) of E5-3.3a hold (SQJ-7.3); for E5-3.4, two or more branches have no `Deduplicate` (SQJ-7.4), the same-home-`Scan` condition of E5-3.4a not applying; for E5-3.5, the branch meets SQJ-7.5 and the summary's `aggregate.of` is the dataset of its measured instance. |

## SQJ-8 Generation

| ID | Rule |
|---|---|
| SQJ-8.1 | **Joins.** A `Join` is generated with the join of its kind and its `ON` condition as an expression of the query: values written in the query are bound parameters, never literals (E6-4.11). Its SQL shape is internal and fixed by golden files (E6-4.14); its meaning is SQJ-5. |
| SQJ-8.2 | **ClickHouse.** Outer joins rely on `join_use_nulls = 1` (E6-7.8). On ClickHouse an outer join is `E6-01` unless its `ON` condition is a conjunction (one conjunct included) with at least one top-level `AND` conjunct `x = y` in which one side reads only columns of the left input and the other only columns of the relation the join names, every other top-level conjunct reading columns of one of the two only. It is located at `/sql`, its message naming the joined relation, and checked after E5 and before any SQL is written: after the check of E6-7.1 and before that of E6-7.12, joins in text order. It is never rewritten into a join of another kind. An outer join this rule admits that the pinned release (E6-7.10) cannot execute with the settings of E6-7.8 is a specification defect (`spec-defect`, WF-6.5), never an implementer's choice. An inner join with any `ON` condition is generated as an inner join or as a cross join followed by a filter, which give the same rows. |

## SQJ-9 Diagnostics

| Code | Stage | Condition |
|---|---|---|
| `EQRY-05` | E1 (row 1) | A join construct outside the subset (SQJ-2.2), two equal exposed names (SQJ-2.3), an unqualified reference or a reference of more than two parts (SQJ-2.4), an aggregate, window function or `USER_ATTRIBUTE` in `ON` (SQJ-2.5), a dimension item that reads two relations (SQJ-2.6) |
| `E_NAME_NOT_FOUND` | E2 (row 3) | A relation of `FROM` that does not resolve or is not authorized (SQJ-3.1); a qualifier that names no relation in scope (SQJ-2.4, SQJ-2.5) |
| `E_METRIC_IN_DIMENSIONS` | E2 (row 4) | A metric named in `ON` without `AGG(…)` (SQJ-3.3) |
| `E0F-03` to `E0F-08` | E2 (row 12b) | A type error in `ON`, or an `ON` condition that is not boolean (SQJ-2.5) |
| `EQRY-15` | E2 (row 12b, after `EQRY-14`) | `AGG(…)` of a semi-additive, context or window metric, or of a metric that reads one, in a query with a join (SQJ-3.4) |
| `E6-01` | E6 (ClickHouse) | An outer join whose `ON` condition has no equality between the two inputs, or has a conjunct that reads both inputs other than such an equality (SQJ-8.2) |

No new runtime code: every condition is known before generation (P6).

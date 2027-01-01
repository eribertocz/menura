# E4 Build the logical plan

## E4-1 Purpose

Build a dialect-neutral logical plan (P5) whose result is exactly the Apache Ossie Layer 3
lowering, with row policies, additivity rules and context modifiers applied.

## E4-2 Input and output

| | Content |
|---|---|
| Input | Branches (E3), bound query, security context, internal model (no catalog state: every evidence-based decision belongs to E5) |
| Output | Logical plan: a tree of typed nodes (E4-3) |

## E4-3 Plan nodes

| ID | Node | Meaning |
|---|---|---|
| E4-3.1 | `Scan(relation)` | Read a catalog relation. Every `Scan` reads only the visible rows of its dataset (E4-6.5c). |
| E4-3.2 | `Join(left, right, relationships, kind, condition)` | Join two inputs. In the SQL form, the right input may be the root of a value query instead of a `Scan` (SQN-4.6). Wide-table form: along one relationship, `relationships` that relationship and `condition` its key equality; `kind` is `left` unless evidence allows `inner` (set only in E5). Along a temporal relationship, rows match as VAL-2.8 states. SQL form with joins: the join as the query writes it (SQJ-5.3): `kind` `inner`, `left`, `right`, `full` or `cross`, `condition` its `ON` condition (none for `cross`), and `relationships` the relationships it follows, possibly none (SQJ-4.2). |
| E4-3.3 | `Filter(input, predicate)` | Keep rows where the predicate is TRUE. A `Filter` never applies a row policy (E4-6.11). |
| E4-3.4 | `SemiJoin(input, path, predicate)` | Keep the rows of `input` for which at least one related row exists along `path` and every related row along it satisfies `predicate` (used only for policy propagation, E4-6.5a; a row-policy node, E4-6.11). A row with a NULL foreign key never matches. Along a temporal relationship, the related rows are the versions that cover the row's `from_time` (VAL-2.8), and a row whose `from_time` is NULL never matches. |
| E4-3.5 | `Deduplicate(input, group, identity)` | Keep one row per (`group`, `identity`) pair: `group` is the `Aggregate` key values after time-grain truncation, NULLs compared equal, and `identity` is the home row identity (E4-4.0f). In a SQL-form query with a join, a row whose `identity` is NULL is removed (SQJ-5.2), because an outer join can pad the instance the identity belongs to. |
| E4-3.6 | `Aggregate(input, keys, components)` | Group and evaluate components |
| E4-3.7 | `Stitch(branches, keys)` | Combine branches by dimension keys (E4-5) |
| E4-3.8 | `Project(input, expressions)` | Compute output columns |
| E4-3.9 | `Sort(input, items)` | Order |
| E4-3.10 | `Limit(input, n)` | Limit |
| E4-3.12 | `Population(dataset, population, grain, periods)` | Output the expected (entity, period) pairs of `population` (POP-3) at `grain` over `periods`, the query's unit of periods (ADD-4.7). It reads V(D) of `dataset` (E4-6.5, E2-4.9). |
| E4-3.13 | `Snapshot(input, expected, rule)` | Reduce the rows of `input` to one value per (result group, entity) under the semi-additive `rule` (ADD-3.2, E4-7), `expected` being the output of a `Population` |
| E4-3.14 | `Periods(from, to, grain)` | One row per period start at `grain`, from the period of `from` to the period of `to`, both included, truncated as POP-3.5 states; the unit of periods of a semi-additive branch with a `date_range` on `over` (E4-7.6) |
| E4-3.15 | `ToDate(input, dimension, grain, range)` | Repeat each row of `input` once for each query-grain period of `dimension` whose to-date interval contains the row (E4-8.5) |
| E4-3.16 | `Lookup(result, value, mapping)` | Attach to each row of `result` the components of the row of `value` that `mapping` selects, or their empty-input values (E4-8.7) |
| E4-3.17 | `RowPolicy(input, dataset, policies, predicate)` | Keep the rows of `input`, a `Scan` of `dataset` (or, after E5-3.5, of a summary of it), for which `predicate`, the row filter `G AND R` of `dataset` for the user (E4-6.2 to E4-6.4), is TRUE; `policies` is the applicable set of `dataset` (E4-6.13). A row-policy node (E4-6.11). |
| E4-3.18 | `Concatenate(inputs)` | The rows of every input, inputs in order; every input has the same output schema (a `UNION ALL` operand gets a casting `Project` first, SQN-5.5). Used for the grouping sets of a SQL-form query (SQG-5.1) and for `UNION ALL` (SQN-5.5). |
| E4-3.19 | `SetOperation(kind, all, inputs)` | Combine the rows of two inputs by `UNION` (distinct only), `INTERSECT` or `EXCEPT`, `all` or distinct, NULLs compared equal (SQN-5); `UNION ALL` is a `Concatenate` (E4-3.18) |
| E4-3.20 | `Distinct(input)` | Keep one row of each set of equal rows, NULLs compared equal (SQN-5.4) |
| E4-3.21 | `WindowFunctions(input, functions)` | Compute the window functions of a SQL-form block over its rows, each with its partition, order and frame (SQN-6) |
| E4-3.22 | `SingleRow()` | One row with no column: the input of the `Project` of a block without `FROM` (SQN-2.10, from 1.9.0) |

The window extension adds the node `Window(input, dimension, window, keys)`, defined by WIN-6.2.

The ranking extension adds the node `Rank(input, rankings)`, defined by RNK-6.2.

- **E4-3.11** Every node carries its output schema (names, logical types, nullability) and its origin. Column names and the order of the inputs of a multi-node plan follow E6-4.12.

## E4-4 Branch plan

For each branch, in order (for a SQL-form query with a join, as SQJ-5.1 states):

1. **E4-4.0a** `Scan` the home dataset.
2. **E4-4.0b** Apply the row policies so that the home `Scan` reads its visible rows (E4-6.5): a `RowPolicy` for its own applicable policies (E4-3.17), then a `SemiJoin` for each relationship that E4-6.5 follows.
3. **E4-4.0c** `Join` the join tree with `left` joins, in path order, one `Join` per join instance (E3-4.2a). Each joined `Scan` reads the visible rows of its dataset (E4-6.5c).
4. **E4-4.0d** `Filter` with the query filters, as one conjunction, followed by the `date_range` predicate of QRY-4.2 when the query has one. FALSE and NULL remove the row.
5. **E4-4.0e** If the branch has at least one `Join` and at least one metric component, insert `Deduplicate(group, identity)` before its `Aggregate`, whatever keys the model declares: a home row counts once in **each** group it matches, as Apache Ossie Layer 3 section 4 requires. Only E5 may remove it, with evidence (E5-3.2). A dimension-only branch never gets one.
   **E4-4.0f** `group` is the `Aggregate` key values after time-grain truncation, with NULLs compared equal. `identity` is one row-number column **synthesized** over the home `Scan` (in a SQL-form query with a join, the `Scan` of the branch's measured instance, SQJ-5.1) (Apache Ossie Layer 2 section 3.2), so no declared key has to be trusted; results do not depend on the numbering.
6. **E4-4.0g** `Aggregate` by the dimension keys with the branch's components.

- **E4-4.1** Unmatched home rows fall into the NULL group of a dimension, including, along a temporal relationship, a row whose `from_time` no version covers (VAL-2.10). That group is kept, never dropped, so totals always add up; the explanation states when the plan can produce a NULL group and which relationship causes it. In a SQL-form query with a join, NULL groups follow the join kinds the query writes (SQJ-5.5).
- **E4-4.2** A branch plan with no `Stitch`, no `Lookup` and no remaining `Deduplicate` after E5 is a **simple plan**; E6 generates it as one aggregate query over the joins, followed by the `Rank` and `Filter` of RNK-6.1 when the query has `rankings`.

## E4-5 Stitching branches

With two or more branches, the plan MUST equal Apache Ossie Layer 3 section 5.5:

1. **E4-5.0a** The keys are the distinct dimension tuples present in at least one branch, NULLs equal.
2. **E4-5.0b** For each key and branch, a component takes the branch's value if the branch has a row for that key, and its **empty-input value** otherwise (`SUM` → NULL, `COUNT` → 0, as defined by its expression over no rows).
3. **E4-5.0c** Metrics are evaluated from their components after stitching.

- **E4-5.1** A NULL group (a branch row whose key is NULL) and a missing branch row are different: the first supplies values, the second empty-input values.
- **E4-5.2** Without dimensions, each branch has exactly one row.

## E4-6 Row policies

| ID | Rule |
|---|---|
| E4-6.1 | Row policies are injected here, before E5, as `RowPolicy` and `SemiJoin` nodes (E4-6.11) directly over the `Scan` of their dataset, so that every `Scan` reads only the visible rows of its dataset (E4-6.5). No later stage may remove, weaken or move them above an aggregate. |
| E4-6.2 | **Evaluation.** For a dataset and a user, the row filter is `G AND R`, computed in this order: (1) drop every policy the user is exempt from (`exempt_roles`); (2) `R` is the AND of the remaining policies without `roles` (TRUE if none); (3) `G` is the OR of the conditions of the remaining policies whose `roles` include one of the user's roles. If the dataset has no policy with `roles`, `G` is TRUE. |
| E4-6.3 | **Exemption.** An exemption removes only that policy. If the user is exempt from **every** role-scoped policy of the dataset, `G` is TRUE. |
| E4-6.4 | **No grant.** Otherwise, if no remaining role-scoped policy lists one of the user's roles, `G` is the constant `FALSE`: the user sees no rows. Access is denied by a false predicate, never by an error that reveals data exists. |
| E4-6.5 | **Visibility.** The visible rows V(D) of a dataset D are defined recursively: the rows of D that pass its own applicable policies (E4-6.2–E4-6.4) and that, for each usable many-to-one relationship from D to a dataset D' that has row policies or reaches one, satisfy E4-6.5a against V(D'). A row that is not visible is removed, never kept with NULL dimensions. |
| E4-6.5a | **Propagation step.** Along a many-to-one relationship from D to D', a row of D is visible only if at least one related row exists in D' and every related row is in V(D'). A row with a NULL foreign key is never visible, because it cannot be proven allowed (deny by default). Along a temporal relationship, the related rows are those of VAL-2.8, and a row whose `from_time` is NULL or covered by no version is never visible (VAL-2.17). |
| E4-6.5b | **Cycles.** While V(D) is computed, a relationship that leads back to a dataset already on the current chain of relationships is not followed. |
| E4-6.5c | **Every scan.** Every `Scan` of a plan, home or joined, including the anchor of a dimension-only branch, reads V(D) of its dataset. Joined dimension values from rows that are not visible never appear. **Shared visible rows.** V(D) is planned once per plan for each pair (D, A), where A is the set of datasets on the current chain of E4-6.5b that are reachable from D (E0E-6); every `Scan` and every `SemiJoin` (E4-3.4) that reads V(D) for the same pair reads that one node, and E6 emits it once (E6-4.12). In a model whose relationship graph has no cycle, A is always empty, so V(D) is planned once per dataset. Sharing changes neither which rows are visible nor the explanation (E4-6.10): it bounds planning by R13 and the SQL by R14. |
| E4-6.6 | **Several relationships.** E4-6.5 applies to each such relationship of D separately, including several relationships to the same dataset: the row must be visible along each. |
| E4-6.7 | **Dimension listing.** Dimension-only queries are governed by their own datasets' access and policies. "Own" means only that the policies of metric home datasets that are not on the branch do not apply. Propagation (E4-6.5) applies to the anchor, as to every `Scan` (E4-6.5c). |
| E4-6.8 | **Context modifiers never remove policies.** A modifier that removes a dimension or filter from a metric's context (E4-8, WIN-6.1) applies only to query filters and dimensions, never to row policies. |
| E4-6.9 | Attribute values are bound parameters (SEC-3.5). A policy needing an absent attribute fails compilation (`ESEC-02`) only when it is **applicable**: it remains after exemption (E4-6.2 step 1) and either has no `roles` or lists one of the user's roles. A policy the user is exempt from, or one that grants none of the user's roles, never fails. `ESEC-02` is located at `/attributes` of the security context, and its message names only the missing attribute, never the policy, its dataset or its condition (PLN-5.2, SCY-4a.1). Branches are visited in branch order (E3-4.3). Within each branch, policies are visited for the home dataset first, then for the other datasets whose policies take part in V(D) of the home dataset (E4-6.5), ordered by the length of their shortest path from the home dataset, then by normalized name; then the population dataset of a semi-additive branch (E2-4.9) and the datasets that take part in its V(D), in the same order from the population dataset; each dataset is visited once per query. Within a dataset, policies are visited in CON-5 order of their names (E0H-1.4), and each condition's attributes in order of appearance; the first missing attribute is reported. In a SQL-form query with a join, datasets are visited as SQJ-5.7 states. |
| E4-6.9a | **Empty list attribute.** `x IN (USER_ATTRIBUTE('a'))` is FALSE and `x NOT IN (USER_ATTRIBUTE('a'))` is TRUE when `a` is an empty list, whatever `x` is, NULL included, as SQL `= ANY` over an empty set. |
| E4-6.9b | **Now in a row policy.** An applicable policy (E4-6.9) whose condition uses `CURRENT_DATE`, `CURRENT_TIME` or `CURRENT_TIMESTAMP` needs `reference_time` (QRY-2). Without it, compilation fails with `EQRY-03`, located at `/query`, its message naming neither the policy nor its dataset (SCY-4a.1). Policies are visited as in E4-6.9, after every `ESEC-02` check. |
| E4-6.10 | Joins added only for propagation never add output columns, and the explanation names the policies without showing any value. |
| E4-6.11 | **Row-policy nodes.** The `RowPolicy` (E4-3.17) and `SemiJoin` (E4-3.4) nodes are the *row-policy nodes*, and no other node applies a row policy. In the logical plan representation (P5) they are node kinds of their own, distinct from a `Filter` of a query predicate, so that no stage can take one for the other. The `Scan` of the related rows inside a `SemiJoin` (E4-3.4) is part of that node. The node kind is internal: E6 generates a `RowPolicy` exactly as a `Filter` with the same predicate over the same input, and no output names the node kind, so the SQL, `parameters`, lineage, explanation, audit record and `data_versions` are those of a plan that applies the same policies with a `Filter`, byte for byte. |
| E4-6.12 | **Only E4 builds them.** Row-policy nodes are built only by E4, over a `Scan` (E4-4.0b, E4-6.5c), including the `Scan` that a `Population` reads (E4-3.12). E5 never builds, removes, reorders or changes one, except as E5-6.1 allows: it drops them only together with the `Scan` they read, and it moves them onto a summary `Scan` with every base field mapped (E5-3.5a). |
| E4-6.13 | **One applicable set.** For each dataset read by the plan, the *applicable set* is the policies of E4-6.9 that are applicable to the user (they remain after exemption and have no `roles` or list one of the user's roles), in CON-5 order of their names. It is computed once per compilation, together with the row filter `G AND R` of E4-6.2 to E4-6.4, and that one computation gives the `predicate` and `policies` of the dataset's `RowPolicy`, the `ESEC-02` and `EQRY-03` checks (E4-6.9, E4-6.9b), the `E4-6.10` explanation entries (with the one addition below), the `security_policies` of lineage (PLN-4.7) and the `row_policies` of the audit record (PLN-6.6). No other stage recomputes which policies apply. When no applicable policy has `roles` but the dataset has a role-scoped policy that the user is not exempt from (E4-6.4), the applicable set holds only the policies without `roles`, and `G` is the constant `FALSE`. In that case, and only for the `E4-6.10` explanation entries, the same computation also names the role-scoped policies the user is not exempt from, because they are what makes `G` `FALSE` (PLN-7.3); lineage and the audit record keep the applicable set. Explanations stay byte-identical to the output before 1.7.0 (E4-6.11). |
| E4-6.14 | **Permissions document.** When the model was loaded with a permissions document (PRM-3), PRM-5 replaces E4-6.2 to E4-6.6, decides the predicate of E4-3.17 and the applicable set of E4-6.13, and adds the row-policy node `RowPolicyUnion` (PRM-5.7) to those of E4-6.11; every other rule of E4-6 reads "visible rows" as PRM-5.3 defines them. |

## E4-7 Additivity

Semi-additive metrics (balances, inventory) are planned as defined by the
[additivity extension](../extensions/additivity.md) and the
[population extension](../extensions/population.md), with `Population` and `Snapshot` nodes.

| ID | Rule |
|---|---|
| E4-7.1 | **Evaluation.** In each evaluation unit (ADD-4.7), each component of the metric is evaluated per (result row, entity, `over` truncated to `snapshot_grain`); `aggregation` is then applied per entity across those values; the entity values of each component are then combined with the recomposition function of its aggregate (E0G-3: `SUM` and `COUNT` by `SUM`, `MIN` by `MIN`, `MAX` by `MAX`). The metric expression is evaluated from the combined components, as after stitching (E4-5.0c). A semi-additive metric has only distributive components (E0G-4.1), so every component has a recomposition function. |
| E4-7.2 | **Average.** `aggregation: avg` averages an entity's values over the periods of the unit where the entity has a value after `missing` and `nulls` apply. |
| E4-7.3 | **Periods with data.** The periods with data (ADD-4.7) are the periods of the home rows that pass the row policies and the query filters, for any entity, rows with a NULL value included. |
| E4-7.4 | **Date range.** The query `date_range` bounds the unit only when its dimension is `over`; otherwise it is a query filter like any other. |
| E4-7.5 | **Carry-forward read.** The read that finds carried values keeps the row policies and the other query filters, and drops only the `date_range` predicate on `over`. |
| E4-7.6 | **Rows that do not exist.** A carried row keeps the fields of the row it carries. A row added for `missing: zero` has its `entity` fields from the population, its `over` field set to the first instant of its expected period, and NULL for every other home field; it is not filtered by the home dataset's row policies, because its entity already comes from the visible rows of the population (E2-4.9); it joins like a home row, along a temporal relationship with the `from_time` value of VAL-2.11, and can fall into the NULL group (E4-4.1). Query filters apply after these rows are added. The periods of a unit are every `snapshot_grain` period of the queried range (ADD-4.7): with a `date_range` on `over`, every period inside it, whether it has data or not; without one, the periods with data (E4-7.3). |
| E4-7.7 | **Missing under `per_entity`.** With `selection: per_entity`, an entity is missing when it is expected in the last (or first, per `aggregation`) period of the unit and has no row in the unit. |
| E4-7.8 | **Grain of a plain `over`.** A query dimension `over` without a time grain has grain `day` for a `date` and the source precision for a `timestamp` (ADD-4.9). In the SQL form, `DATE_TRUNC('<grain>', over)` counts as that grain. `E4-03` is located at the `time_grains` entry, else at the dimension, else at the SQL `SELECT` item. |
| E4-7.9 | **Non-additive.** A non-additive metric plans exactly as its deduced additivity. It never uses a summary (SUM-3.2). |

## E4-8 Context modifiers

A context metric C with base B (CTX-2.1) is planned from the query itself: B is evaluated
at the result rows, and once more in a modified context, the **context query** of C. The
[context extension](../extensions/context.md) defines the values; this section defines the plan.

| ID | Rule |
|---|---|
| E4-8.1 | **Result rows.** The query is planned as if it also selected B: B's components join the query's branches (E3) like those of any query metric. They supply B's value at each result row and their keys take part in stitching (E4-5.0a). B is an output column only if the query selects it. So the result rows of a context metric are those of its base without the modifier (CTX-3a.1, CTX-3a.4). |
| E4-8.2 | **Context query.** The context query Q<sub>C</sub> of C is the bound query with B as its only metric, without `order_by`, `limit` or `rankings`, changed as E4-8.3 to E4-8.5 state for C's modifier, and keeping only the query's `paths` entries that its own branches use, so a context query never fails on an entry the query needs only for a removed dimension. It is planned by E3, E4 and E5 like a query, with its own branches, and is never stitched with the query's branches: it is read only through a `Lookup` (E4-8.7). A window query also reads the query's result keys (WIN-6.3). Every branch of Q<sub>C</sub> reads the visible rows of its datasets (E4-6.5, E4-6.8). Two context metrics share one context query when they have the same base and the same normalized modifier: the same `type`; for `share_of_total`, the same set of removed query dimensions (`all` removes every one); otherwise the same `time_dimension`, `grain` and `offset`, names compared under E0D-1.1. |
| E4-8.3 | **`share_of_total`.** Q<sub>C</sub> has the query's dimensions without the `remove` fields (none with `remove: "all"`), and the `time_grains` of the dimensions it keeps. Filters and the `date_range` are unchanged (CTX-3.3). The mapping matches each kept dimension. C's value is B at the result row divided by B in Q<sub>C</sub>, as a 64-bit float; it is NULL when either is NULL or the divisor is zero (CTX-3.4). |
| E4-8.4 | **`prior_period`.** Q<sub>C</sub> has the query's dimensions and `time_grains`. A `date_range` on `time_dimension` is replaced by its shift: the range from the first day of the shifted query-grain period that contains `from` to the last day of the shifted query-grain period that contains `to`, each period shifted as CTX-3a.2 states. Every other filter, and a `date_range` on another dimension, is unchanged (CTX-3.2). The mapping matches every dimension other than `time_dimension`, and matches the time key of Q<sub>C</sub> with the result row's time key shifted as CTX-3a.2 states. C's value is B evaluated from the matched components. |
| E4-8.5 | **`period_to_date`.** Q<sub>C</sub> has the query's dimensions and `time_grains`, and no `date_range` when the query's `date_range` is on `time_dimension`; every other filter is unchanged (CTX-3a.1). In each branch of Q<sub>C</sub>, a `ToDate` follows the query filters (E4-4.0d) and precedes the `Deduplicate` and the `Aggregate`. A row whose time value x lies in the query-grain period p is repeated once for each query-grain period t from p onwards that lies in the same `grain` period as p, with t as its time key (for week periods and `grain: year`, the ISO week-numbering year); a row with a NULL time value is removed. When the query's `date_range` is on `time_dimension`, only the periods t that overlap it are kept. The `Deduplicate` group includes t, so a home row counts once for each t (E4-4.0f). The mapping matches every dimension. C's value is B evaluated from the matched components. |
| E4-8.6 | **Query grain.** For E4-8.4 and E4-8.5, the time key is the one query dimension whose field is `time_dimension`, at its `time_grains` grain, or at grain `day` for a `date` field without one; in the SQL form, `DATE_TRUNC('<grain>', <field>)` counts as that field at that grain, as E4-7.8 states. It is `E4-02` (CTX-3.1), located at the query metric that reads C, when no query dimension or more than one has that field, when it is a `timestamp` without a time grain, when its grain is coarser than `grain`, and for `period_to_date` when the query grain is `week` and `grain` is `month` or `quarter`, because weeks do not nest in them. The order of grains is `day`, `week`, `month`, `quarter`, `year`, each finer than the next. |
| E4-8.7 | **Lookup.** After the query's `Stitch` (or its single branch), one `Lookup` per context or window query (WIN-6.1), in the order of E4-8.8, attaches the components of B from Q<sub>C</sub>. Each result row matches at most one row of Q<sub>C</sub>, keys compared with NULLs equal (E4-5.0a). A row with no match takes the empty-input value of each component (E4-5.0b), and so does a row whose time key is NULL under E4-8.4 and E4-8.5. A `Lookup` never adds or removes a result row. Metric values are then evaluated as E4-5.0c states. |
| E4-8.8 | **Order.** Context and window queries (WIN-6.1) are ordered together, by the first context or window metric that needs each, found by walking the query's metrics in order and, depth first, the metrics each derived metric reads, in the order its expression writes them. Their branches follow the query's branches in branch order (E3-4.3), each context query's branches in its own E3-4.3 order. |
| E4-8.9 | **Summaries.** E5-3.5 is not considered for a branch of Q<sub>C</sub> with a `ToDate`, nor for a branch with a `Window` (WIN-6.4). Every other branch of a context query uses a summary under the same conditions as a query branch, its own range being the one E4-8.3 to E4-8.5 give it (CTX-3.6). |

## E4-9 Order and limit

With `rankings`, `Rank` and its `Filter` precede `Sort` and `Limit` (RNK-6.1), and `Sort` may read rank outputs.

- **E4-9.1** `Sort` uses the query's explicit items only; ties are impossible because a limit requires a total order (QRY-4.6).
- **E4-9.2** Without `order_by`, the row order is undefined, as in Apache Ossie.
- **E4-9.3** **Output names.** E4 names each output column as the result binding states (QRY-8.1, QRY-8.3). With `result_binding: json`, before any other E4 check, it reports `E_NAME_COLLISION` for the first pair of equal names (QRY-8.4, E2-5 row 17a).

## E4-10 Diagnostics

| Code | Condition |
|---|---|
| `E_NAME_COLLISION` | With the JSON result binding, two equal output names (E4-9.3) |
| `ESEC-02` | An applicable row policy needs an absent attribute |
| `EQRY-03` | An applicable row policy needs `reference_time` and the query has none (E4-6.9b) |
| `E4-02` | A context modifier needs a time dimension the query lacks, at a coarser grain, or a `timestamp` without a time grain (E4-8.6) |
| `E4-04` | A window metric needs a time dimension the query lacks, has it twice or as a `timestamp` without a time grain, or reads a `trailing` window at a grain other than its `grain` (WIN-5.2, WIN-5.4); located at the query metric that reads the window metric |
| `E4-03` | Query grain of a semi-additive `over` finer than its `snapshot_grain` (ADD-4.9, E4-7.8); located at the `time_grains` entry, else the dimension, else the SQL `SELECT` item |

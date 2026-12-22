# Extension: window metrics

**Key:** `window` · **Attached to:** Metric

## WIN-1 Purpose

Declare once in the model a running total (`cumulative`) or a moving window over the last N
periods (`trailing`) of a metric, so that every consumer gets the same number in standard SQL,
on every engine (P3). Apache Ossie leaves windowing to engine extensions that preserve its
no-duplication guarantee (Apache Ossie Layer 2, sections 5.3 and 8); this extension
is one, and is deprecated when Apache Ossie defines windowing natively (section 4.3).
Year-to-date and other period-to-date values stay with the context extension
(`period_to_date`, CTX-2), so each number has one definition.

## WIN-2 Schema

```json
{"window": {"base": "<metric>", "time_dimension": "<dataset.field>", "type": "cumulative"}}
{"window": {"base": "<metric>", "time_dimension": "<dataset.field>", "type": "trailing", "periods": 3, "grain": "month"}}
```

| ID | Key | Required | Meaning |
|---|---|---|---|
| WIN-2.1 | `base` | Yes | The model metric evaluated in the window. The window metric's Apache Ossie `expression` MUST be `AGG(<base>)`, as CTX-2.1 states. |
| WIN-2.2 | `time_dimension` | Yes | `dataset.field` of kind `date` or `timestamp`, the dataset reachable from each home dataset of the base, as CTX-5.1.4 states. |
| WIN-2.3 | `type` | Yes | `cumulative`: every period up to the row's period. `trailing`: the row's period and the `periods` − 1 periods before it. |
| WIN-2.4 | `periods` | `trailing` only | A positive integer N. |
| WIN-2.5 | `grain` | `trailing` only | `day`, `week`, `month`, `quarter` or `year`: the unit of `periods`. |

## WIN-3 Bases

| ID | Rule |
|---|---|
| WIN-3.1 | **Evaluated from base rows.** The base may be additive, non-additive (`AVG`, `COUNT(DISTINCT …)`, `MEDIAN`) or derived. The window changes only which source rows each component reads (WIN-4.2); each component is evaluated from those rows. So a 90-day trailing `COUNT(DISTINCT customer_id)` counts each customer once over the 90 days, never the sum of daily counts. |
| WIN-3.2 | **Derived bases: inputs first.** A window over a derived metric windows each input, then applies the formula (DER-4.1): a 3-month trailing rate is the 3-month numerator divided by the 3-month denominator, never the mean of monthly rates. |
| WIN-3.3 | **No semi-additive base.** A base that declares `additivity` with `type: semi_additive`, or reads such a metric through derived metrics, is `E0C-78`, for the reason of `E0C-65`: a window of snapshots has no meaning. |
| WIN-3.4 | **One level.** A base that is a window or context metric, or reads one through derived metrics, is `E0C-77`. A context metric whose base is or reads a window metric is `E0C-64` (CTX-5.1.3). A derived metric may read window metrics. |
| WIN-3.5 | **Average of period totals.** The mean of the last N monthly totals is the derived metric `AGG(<trailing sum>) / N`; a window over an `AVG` base averages rows, not periods. Periods without rows count in N (WIN-4.4). |

## WIN-4 Meaning

Let `g` be the query grain of `time_dimension` (WIN-5.1), `t` a result row's time key (a period
of grain `g`) and `d` the values of its other dimensions.

| ID | Rule |
|---|---|
| WIN-4.1 | **Period index.** For a period p of grain `g`, its time value truncated as QRY-4.1 states (in the query `time_zone` for a `timestamp`), `index(p)` is an integer: for `day`, the days since 0001-01-01; for `week`, the days from 0001-01-01 (a Monday) to the Monday of p's ISO week, divided by 7; for `month`, 12 × (year − 1) + (month − 1); for `quarter`, 4 × (year − 1) + (quarter − 1); for `year`, year − 1. Only differences of indexes are used, so the origin is not observable. |
| WIN-4.2 | **Window and input set.** The window W(t) is the set of periods p of grain `g` with index(p) ≤ index(t) for `cumulative`, and with index(t) − N < index(p) ≤ index(t) for `trailing`. The value at (d, t) is the base evaluated, component by component, over the source rows that (1) are visible (E4-6.5), (2) pass every query filter except the one WIN-4.3 exempts, (3) have dimension values d, NULLs compared equal (E4-5.0a), and (4) have a time value whose period of grain `g` is in W(t). Each such source row contributes once (Apache Ossie Layer 2, section 8). |
| WIN-4.3 | **Filters.** The query `date_range` on `time_dimension` never restricts the input set: it selects result rows only, through the result rows of the base (WIN-4.5). Every other filter restricts the input set, as Apache Ossie requires of every filter: a query filter (QRY-3.4) that reads `time_dimension`, a `date_range` on another time dimension, and in the SQL form, which has no `date_range`, a `WHERE` predicate on the time field. A running total shown from March that still counts January and February is written with `date_range`, never with a filter. |
| WIN-4.4 | **Partial and empty periods.** A result period counts whole: with grain `month` and a `date_range` from 15 March to 15 May, the March value also reads 1 to 14 March and the May value reads to 31 May, as CTX-3a.1 states for `period_to_date`. W(t) is defined on the calendar, not on the rows: a period without source rows is still a period of W(t), so a 3-month window for April reads February to April even when March has no row. |
| WIN-4.5 | **Result rows.** The result rows of a window metric are those of its base without the window (E4-8.1). A period without base rows has no result row unless another query metric gives it one; filling missing periods is F27. When another metric gives such a row, the window metric takes its full window value there. |
| WIN-4.6 | **Empty input.** When the input set is empty, each component takes its empty-input value (E4-5.0b): `SUM` gives NULL and `COUNT` gives 0. A result row whose time key is NULL takes the empty-input values. A source row whose time value is NULL is in no window. |
| WIN-4.7 | **Partitioning.** Every query dimension other than the time key partitions the window (condition 3 of WIN-4.2), the NULL group included (E4-4.1). A dimension derived from time partitions it too: with dimensions `calendar.year` and the month of `time_dimension`, a `cumulative` value restarts each year, and a 3-month `trailing` value for January reads January only. A dimension reached along a temporal relationship partitions by the version each row joined (VAL-2.8). |
| WIN-4.8 | **Security.** The input set holds only visible rows, whatever the window: a modifier never removes a row policy (E4-6.8). A user whose policies hide 2023 gets running totals that start in 2024. The time dimension is a query dimension (WIN-5.1), authorized by E2-4.2. A window metric is restricted as a context metric is (SCY-5.1.8), and `model_inputs` lists `time_dimension` (DEP-3.7). |
| WIN-4.9 | **Model constants.** `periods` and `grain` are model constants (E6-4.11). The window reads no `reference_time` and adds no query value. |

## WIN-5 Query grain

| ID | Rule |
|---|---|
| WIN-5.1 | **Time key.** The time key is the one query dimension whose field is `time_dimension`, at its `time_grains` grain, or at `day` for a `date` without one, as E4-8.6 states; in the SQL form, `DATE_TRUNC('<grain>', <field>)` counts as that field at that grain. |
| WIN-5.2 | **Required.** A query that reads a window metric and has no such dimension or more than one, or has it as a `timestamp` without a time grain, is `E4-04`, located at the query metric that reads the window metric. The compiler never guesses one window for a whole range (P1). |
| WIN-5.3 | **`cumulative`.** Any query grain: the value at t is the running total to the end of period t. |
| WIN-5.4 | **`trailing`.** The query grain MUST equal `grain` (`E4-04`): a coarser grain has no single window per row, and a finer grain has two plausible meanings (calendar-aligned or rolling). |

## WIN-6 Planning

| ID | Rule |
|---|---|
| WIN-6.1 | **Window query.** A window metric is planned as a context metric (E4-8.1, E4-8.2, E4-8.7, E4-8.8): its window query Q<sub>W</sub> is the bound query with B as its only metric, the query's dimensions and `time_grains`, no `order_by`, `limit` or `rankings`, the `paths` entries its branches use, and every filter except the `date_range` that WIN-4.3 exempts. The `Lookup` mapping matches every dimension, the time key t included. Two window metrics share one window query when they have the same base, `time_dimension`, `type`, `periods` and `grain`, names compared under E0D-1.1. A window query is never shared with a context query. |
| WIN-6.2 | **`Window` node.** `Window(input, dimension, window, keys)` repeats each row of `input` whose period of `dimension` at the query grain is not NULL once for each period t of `keys` whose window W(t) contains that period, with t as its time key; a row with a NULL time value is removed. In each branch of Q<sub>W</sub>, a `Window` follows the query filters (E4-4.0d) and precedes the `Deduplicate` and the `Aggregate`; the `Aggregate` keys include t. The `Deduplicate` group includes t, so a home row counts once for each t however the joins fan out (E4-4.0f). |
| WIN-6.3 | **Keys.** The `keys` of a `Window` are the distinct non-NULL time keys of the query's result rows: the output of its `Stitch` (or single branch), before `Rank`, its `Filter`, `Sort` and `Limit` (RNK-6.1, E4-9). A `Lookup` reads Q<sub>W</sub> only at those keys (E4-8.7), so restricting the repetition to them changes no result, and it keeps a `cumulative` repetition finite. |
| WIN-6.4 | **Summaries.** E5-3.5 is not considered for a branch with a `Window`, as E4-8.9 states for `ToDate`. |
| WIN-6.5 | **Explanation.** E4 records one `WIN-6.1` entry per window query (PLN-7.3), after every `E4-8.2` entry, subject `metric:<name>` of the first window metric that needs it, the entries in the order of E4-8.8; its `reason` names the type, the base and, for `trailing`, `periods` and `grain`, never a value. |

## WIN-7 Generation

| ID | Rule |
|---|---|
| WIN-7.1 | `Window` has model origin (E6-4.12) and an internal SQL shape fixed by golden files (E6-4.14); its meaning is WIN-4.2 with the indexes of WIN-4.1. Its inputs are emitted in operand order: its input, then the result it reads its keys from. |
| WIN-7.2 | **Frame shape.** The generator MAY compute a window with SQL window functions only when every component of B is recomposable (E0G-3), no component argument is a float, and the branch keeps no `Deduplicate`, and then only with a `RANGE` frame over the period index (never `ROWS`), so that periods without rows count (WIN-4.4), evaluated at (d, t) for every t of `keys` whose window holds rows of d. Otherwise it repeats rows by joining them to `keys`. Both shapes return the same result. |
| WIN-7.3 | **Dialects.** The period index uses no function whose week start or time zone depends on a setting (E6-4.10). On ClickHouse, the repetition uses no `ASOF JOIN` and no join condition that needs an experimental setting (E6-7). |

## WIN-8 Diagnostics

| Code | Stage | Condition |
|---|---|---|
| `E0C-74` | E0.d | `base` names no model metric; the window metric's expression is not exactly `AGG(<base>)`; or the metric also has `derived` or `context` (`E0C-74` only, never `E0C-60`) |
| `E0C-75` | E0.e, E0.f | `time_dimension` does not exist or is not reachable from each home dataset of the base (E0.e), or is not of kind `date` or `timestamp` (E0.f), as CTX-5.1.4 states |
| `E0C-76` | E0.c | `periods` is not a positive integer |
| `E0C-77` | E0.d | The base is a window or context metric, or reads one through derived metrics (WIN-3.4) |
| `E0C-78` | E0.d | The base is semi-additive, or reads a semi-additive metric (WIN-3.3) |
| `E4-04` | E4 | The query lacks the window's time dimension, has it twice, has it as a `timestamp` without a time grain, or has a `trailing` window at another grain (WIN-5.2, WIN-5.4) |

### WIN-8.1 Validation details

| ID | Rule |
|---|---|
| WIN-8.1.1 | **Shape, in E0.c.** `window` is an object with `base`, `time_dimension` and `type` (strings), and for `trailing` also `periods` and `grain`. A missing key, a wrong type or a value outside its set is `E0C-03`, except that `periods` given as a JSON number that is not a positive integer is `E0C-76`. A key that the declared type does not list is `E0C-02`; when `type` is missing or invalid, only keys that no type defines are `E0C-02` (E0C-2.4). `time_dimension` is read as CTX-5.1.2 states. `window` is allowed on model metrics only; on a dataset metric of the development format it is `E0C-05`. A window metric with `additivity` is `E0C-36`. |
| WIN-8.1.2 | **Graph.** A window metric adds one edge to its base in the metric graph of DER-5.1.4; a cycle is `E0C-34`. |
| WIN-8.1.3 | **Unusable base.** A window metric whose base is unusable is unusable too, with `W0G-01` at the metric; its query error code is that of the base. |
| WIN-8.1.4 | **Type and classification.** The result type is the base's type, always nullable. A window metric is not a base metric, so E0G-2 does not apply. Its home datasets are those of its base, its recorded additivity is non-additive, and it is never recomposable from a summary (WIN-6.4). Its `kind` in the model description and the model dependencies is `context`, the kind of every modified metric, so neither contract changes. |
| WIN-8.1.5 | **Unchanged codes.** `E_DEFERRED_WINDOWED_METRIC` (E0G-2.2) and `E_WINDOW_IN_WHERE` concern window functions written in expressions and filters (F6), not this extension. |

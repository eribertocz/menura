//! The operations of plan nodes (E4-3 table).

use menura_contracts::types::common::Grain;
use menura_model::expression::{DateValue, Expression};
use menura_model::internal_model::NormalizedName;

use super::PlanNode;
use super::coverage::TemporalCoverage;
use super::items::{
    AggregateComponent, JoinCondition, JoinKind, NamedExpression, SortItem, StitchColumn,
};
use super::lookup::{LookupColumn, LookupKey};
use super::policy_nodes::{RowPolicyOperation, SemiJoinOperation};
use super::population::PopulationRule;
use super::rank::RankColumn;
use super::set_operation::SetOperator;
use super::shift::{PeriodShift, ShiftedRange};
use super::snapshot::SnapshotRule;
use super::to_date::{ToDateGrains, ToDateRange};
use super::window::WindowPeriods;
use super::window_functions::WindowFunctionColumn;
use crate::names::{ColumnName, ColumnPrefix};
use crate::non_empty::NonEmpty;
use crate::paths::FollowedRelationship;
use crate::query_tree::RelationJoinKind;

/// What a plan node does (E4-3). Every node of the table is defined.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Operation {
    /// `Scan(relation)`: read the catalog relation of a dataset.
    Scan {
        /// The dataset whose relation is read.
        dataset: NormalizedName,
        /// The column of the synthesized row identity, a row number over the relation
        /// (E4-4.0f): set only on the home `Scan` of a branch with a `Deduplicate`, and then
        /// the last column of the schema.
        row_identity: Option<ColumnName>,
    },
    /// `Join(left, right, relationship, kind)`: join along one relationship. Its output is
    /// the columns of `left`, then those of `right`.
    Join {
        /// The left input: the home `Scan`, or the previous `Join`.
        left: Box<PlanNode>,
        /// The right input: the `Scan` of the join instance the step reaches.
        right: Box<PlanNode>,
        /// The relationship joined along.
        relationship: NormalizedName,
        /// `left`, unless evidence allows `inner` (set only in E5).
        kind: JoinKind,
        /// The equalities of the relationship's column pairs, in the order written: at least
        /// one (E4-3.2).
        on: NonEmpty<JoinCondition>,
        /// Along a temporal relationship, the coverage a matched version must also meet:
        /// `from_time` over `left`, the range over `right` (VAL-2.8); `None` for a plain one.
        temporal: Option<TemporalCoverage>,
        /// The prefix of every column of `right` (E6-4.12).
        right_prefix: ColumnPrefix,
    },
    /// `Join(left, right, relationships, kind, condition)` of a SQL-form query with a join:
    /// the join as the query writes it (E4-3.2, SQJ-5.1, SQJ-5.3). Its output is the columns of
    /// `left`, then those of `right`; a column of a side the join pads is nullable (SQJ-4.6).
    RelationJoin {
        /// The left input: the `Scan` of the first relation, or the previous `RelationJoin`.
        left: Box<PlanNode>,
        /// The right input: the `Scan` of the relation the join names.
        right: Box<PlanNode>,
        /// The position in `FROM` of the relation the join names, from 1.
        relation: usize,
        /// Its kind, as the query writes it; only E5 may change `left` to `inner` (SQJ-7.3).
        kind: RelationJoinKind,
        /// Its `ON` condition over the columns of `left` and `right`, each read by unqualified
        /// reference; `None` for `cross`.
        condition: Option<Expression>,
        /// The relationships it follows, ordered by normalized name; possibly none (SQJ-4.2).
        relationships: Vec<FollowedRelationship>,
        /// The prefix of every column of `right` (E6-4.12).
        right_prefix: ColumnPrefix,
    },
    /// `Filter(input, predicate)`: keep the rows where the predicate is TRUE. It never applies
    /// a row policy (E4-3.3, E4-6.11).
    Filter {
        /// The input.
        input: Box<PlanNode>,
        /// The predicate.
        predicate: Expression,
    },
    /// The query filter of a `prior_period` context query whose `date_range` is shifted
    /// (E4-4.0d, E4-8.4): keep the rows where `predicate`, the query filters, and the shifted
    /// range are TRUE. The query's dates are bound parameters and the amounts of the shift
    /// are literals (E6-4.11, E6-4.14). Its output is the columns of `input`.
    ShiftedFilter {
        /// The input.
        input: Box<PlanNode>,
        /// The query filters as one conjunction; `None` without filters.
        predicate: Option<Expression>,
        /// The shifted `date_range`.
        range: ShiftedRange,
    },
    /// `SemiJoin(input, path, predicate)`: keep the rows of `input` that are visible along one
    /// relationship (E4-3.4, E4-6.5a). A row-policy node (E4-6.11).
    SemiJoin(SemiJoinOperation),
    /// `RowPolicy(input, dataset, policies, predicate)`: keep the rows of a `Scan` that pass
    /// the row filter of its dataset (E4-3.17). A row-policy node (E4-6.11).
    RowPolicy(RowPolicyOperation),
    /// `Deduplicate(input, group, identity)`: keep one row per (`group` values, `identity`)
    /// pair, NULLs compared equal (E4-3.5). Its output is the columns of `input`.
    Deduplicate {
        /// The input.
        input: Box<PlanNode>,
        /// The `Aggregate` key expressions, after time-grain truncation, over the columns of
        /// `input` (E4-4.0f).
        group: Vec<Expression>,
        /// The columns that identify a home row: the synthesized row identity (E4-4.0f), at
        /// least one.
        identity: NonEmpty<ColumnName>,
    },
    /// `ToDate(input, dimension, grain, range)`: repeat each row of `input` once for each
    /// query-grain period t, from the period p of its time value onwards, that lies in the same
    /// `to_date` period as p (E4-3.15, E4-8.5); a row whose time value is NULL is removed.
    /// Its output is the columns of `input`, then `period`, which holds the first instant of
    /// t, of the type of `dimension`.
    ToDate {
        /// The input: the rows of a branch after its query filters (E4-4.0d).
        input: Box<PlanNode>,
        /// The column of `input` that holds the time value.
        dimension: ColumnName,
        /// The query grain and the `grain` of the modifier.
        grains: ToDateGrains,
        /// The query `date_range` on the time dimension, when the query has one: only the
        /// periods t that overlap it are kept.
        range: Option<ToDateRange>,
        /// The column that holds t.
        period: ColumnName,
    },
    /// `Window(input, dimension, window, keys)`: repeat each row of `input` whose period p of
    /// `dimension` at the query grain is not NULL once for each period t of `keys` whose window
    /// W(t) holds p, with t as its time key (WIN-6.2, WIN-4.2); a row whose time value is NULL
    /// is removed. Its output is the columns of `input`, then `period`, which holds t, of the
    /// type of `key`.
    Window {
        /// The input: the rows of a branch after its query filters (E4-4.0d).
        input: Box<PlanNode>,
        /// The column of `input` that holds the time value.
        dimension: ColumnName,
        /// The query grain and the periods each window holds.
        periods: WindowPeriods,
        /// The result rows the periods t are read from: the query's `Stitch` or its single
        /// branch, before `Sort` and `Limit` (WIN-6.3).
        keys: Box<PlanNode>,
        /// The column of `keys` that holds the time key; its NULL values are not periods.
        key: ColumnName,
        /// The column that holds t.
        period: ColumnName,
    },
    /// `Aggregate(input, keys, components)`: group and evaluate components.
    Aggregate {
        /// The input.
        input: Box<PlanNode>,
        /// The grouping keys, each with its column name.
        keys: Vec<NamedExpression>,
        /// The components evaluated per group.
        components: Vec<AggregateComponent>,
    },
    /// `Stitch(branches, keys)`: combine branches by dimension keys (E4-5). Its output is
    /// the key columns, then `columns`, in order.
    Stitch {
        /// The branch plans, in branch order (E3-4.3), each ending with its `Aggregate`.
        branches: Vec<PlanNode>,
        /// The dimension key columns, which every branch outputs, compared with NULLs equal
        /// (E4-5.0a).
        keys: Vec<ColumnName>,
        /// The component columns, in branch order and, within a branch, in component order,
        /// each with its branch and empty-input value (E4-5.0b).
        columns: Vec<StitchColumn>,
    },
    /// `Lookup(result, value, mapping)`: attach to each row of `result` the components of the
    /// row of `value` that `mapping` selects, or their empty-input values when none matches
    /// (E4-3.16, E4-8.7). Each result row matches at most one row of `value`, and the node
    /// never adds or removes a row. Its output is the columns of `result`, then `columns`, in
    /// order.
    Lookup {
        /// The result rows: the query's `Stitch`, its single branch, or a previous `Lookup`.
        result: Box<PlanNode>,
        /// The context query, up to its `Stitch` or its single branch (E4-8.2).
        value: Box<PlanNode>,
        /// The keys that select the row of `value`, all of which must match; none when the
        /// context query has no dimension and so exactly one row (E4-5.2).
        mapping: Vec<LookupKey>,
        /// The component columns of `value` it attaches, in the component order of `value`.
        columns: Vec<LookupColumn>,
    },
    /// `Project(input, expressions)`: compute the output columns.
    Project {
        /// The input.
        input: Box<PlanNode>,
        /// The output columns, in order, each with its expression.
        expressions: Vec<NamedExpression>,
    },
    /// `Population(dataset, population, grain, periods)`: the expected (entity, period) pairs
    /// of `population` at `grain` over `periods` (E4-3.12, POP-3), one row per pair. Its
    /// output is the `entity` columns of `rule`, then `period`.
    Population {
        /// The visible rows V(D) of `dataset`: its `Scan` under its own row-policy nodes (E4-6.5, E2-4.9).
        input: Box<PlanNode>,
        /// The dataset that declares the population.
        dataset: NormalizedName,
        /// The population.
        population: NormalizedName,
        /// The grain of the periods: the `snapshot_grain` of the metric (POP-3.1).
        grain: Grain,
        /// The query's unit of periods (ADD-4.7): one row per period, each the start of a
        /// period at `grain`.
        periods: Box<PlanNode>,
        /// The column of `periods` that holds the period.
        period: ColumnName,
        /// When an entity is expected, over the columns of `input`.
        rule: PopulationRule,
    },
    /// `Periods(from, to, grain)`: one row per period start at `grain` from the period of
    /// `from` to the period of `to`, both ends included (E4-3.14): the unit of periods of a
    /// query with a `date_range` on a semi-additive `over` (ADD-4.7). It reads no input. Its
    /// output is one column, the period start.
    Periods {
        /// The first day of the range.
        from: DateValue,
        /// The last day of the range.
        to: DateValue,
        /// The grain of the periods.
        grain: Grain,
        /// For a `prior_period` context query, the shift of the range: the periods run from
        /// the shifted query-grain period that contains `from` to the shifted period that
        /// contains `to` (E4-8.4).
        shift: Option<PeriodShift>,
    },
    /// `Snapshot(input, expected, rule)`: reduce the rows of `input` to one value per (result
    /// group, entity) under the semi-additive `rule` (E4-3.13, E4-7.1). With a time `over`,
    /// `expected` is the `Population` output the rule holds. Its output is the `keys` columns
    /// of `rule`, then its `entity` columns, then its `components` columns, one row per
    /// (result group, entity) with a value.
    Snapshot {
        /// The rows of the branch inside the query: its joins and query filters applied
        /// (E4-4.0a–E4-4.0d).
        input: Box<PlanNode>,
        /// The semi-additive rule, with the expected entities and the other rows it reads.
        rule: SnapshotRule,
    },
    /// `PeriodRange(input, coverage)`: keep the rows of `input` whose coverage day, the day of
    /// the `coverage` column (POP-3.5), is on or after the first day of the bound `period_from`
    /// and on or before the last day of the bound `period_to` (CHK-7.4). A row whose coverage
    /// day is NULL is not kept. Built only for the integrity checks and build queries of
    /// summaries; its output is the columns of `input`.
    PeriodRange {
        /// The input.
        input: Box<PlanNode>,
        /// The column of `input` whose day is compared with the bound periods.
        coverage: ColumnName,
    },
    /// `FullJoin(left, right, on)`: a full outer join whose equalities compare with
    /// `IS NOT DISTINCT FROM`, so that NULL values match (CHK-6.6). Built only for the
    /// integrity checks of summaries. Its output is the columns of `left`, then those of
    /// `right`, all nullable.
    FullJoin {
        /// The left input.
        left: Box<PlanNode>,
        /// The right input.
        right: Box<PlanNode>,
        /// The equalities, in order: `left` names a column of `left`, `right` a column of the
        /// output that holds a column of `right`, under `right_prefix`; at least one.
        on: NonEmpty<JoinCondition>,
        /// The prefix of every column of `right` (E6-4.12).
        right_prefix: ColumnPrefix,
    },
    /// `Rank(input, rankings)`: add to each row of `input` one column per entry of `rankings`,
    /// its rank among every row of `input` in its partition (RNK-6.2). It never adds or removes
    /// a row. Its output is the columns of `input`, then the rank columns, in order.
    Rank {
        /// The input: the result rows with their output columns (RNK-6.1).
        input: Box<PlanNode>,
        /// The rank columns, in the order of the `rankings` entries.
        rankings: Vec<RankColumn>,
    },
    /// `Concatenate(inputs)`: the rows of every input, inputs in order (E4-3.18). Every input
    /// has the same columns, by name and type; its output is those columns, each nullable when
    /// it is nullable in one input (SQG-5.1, SQG-6.1).
    Concatenate {
        /// The inputs, in order: at least two.
        inputs: Vec<PlanNode>,
    },
    /// `SetOperation(kind, all, inputs)`: combine the rows of two inputs by `UNION` (distinct
    /// only), `INTERSECT` or `EXCEPT`, `all` or distinct, NULLs compared equal (E4-3.19,
    /// SQN-5.1). Both inputs have the same columns, by name and type; its output is those
    /// columns, each nullable when it is nullable in one input (SQN-5.2).
    SetOperation {
        /// The operator.
        kind: SetOperator,
        /// Whether it keeps duplicates (`ALL`): min(m, n) copies for `INTERSECT ALL`,
        /// max(m − n, 0) for `EXCEPT ALL`; at most one copy otherwise.
        all: bool,
        /// The left input.
        left: Box<PlanNode>,
        /// The right input.
        right: Box<PlanNode>,
    },
    /// `Distinct(input)`: keep one row of each set of equal rows, NULLs compared equal
    /// (E4-3.20, SQN-5.4). Its output is the columns of `input`.
    Distinct {
        /// The input.
        input: Box<PlanNode>,
    },
    /// `WindowFunctions(input, functions)`: add to each row of `input` one column per window
    /// function, computed over the rows of `input` (E4-3.21, SQN-6). It never adds or removes
    /// a row. Its output is the columns of `input`, then the columns of `functions`, in order.
    WindowFunctions {
        /// The input: the rows of a block after its `HAVING` (SQN-6.2).
        input: Box<PlanNode>,
        /// The window functions, in the order their columns follow.
        functions: Vec<WindowFunctionColumn>,
    },
    /// `Sort(input, items)`: order the rows.
    Sort {
        /// The input.
        input: Box<PlanNode>,
        /// The ordering terms, in order.
        items: Vec<SortItem>,
    },
    /// `Limit(input, n)`: keep at most `rows` rows.
    Limit {
        /// The input.
        input: Box<PlanNode>,
        /// The maximum number of rows.
        rows: u64,
    },
}

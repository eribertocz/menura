//! The step of a `Window` node (WIN-6.2, WIN-7, E6-4.14): each row repeated once for each
//! period t of the result rows whose window holds the period p of its time value.
//!
//! The join shape of WIN-7.2: the distinct non-NULL time keys of the result rows, each with the
//! first day of its period, are joined to every input row whose time value is not NULL, and the
//! `WHERE` clause keeps the pairs whose index difference, index(t) − index(p) (WIN-4.1), is at
//! least 0 and, for `trailing`, at most N − 1. Both periods are read as the first day of their
//! period on the calendar of the query time zone (E6-5.2, E6-7.6), so the indexes depend on no
//! session setting (WIN-7.3); N − 1 and the factors of the indexes are literals (E6-4.11). The period
//! column holds t as the result rows hold it.
//! The SQL shape is fixed by golden files only (E6-4.14).

use menura_representations::logical_plan::{
    Operation, PlanNode, SchemaColumn, WindowExtent, WindowPeriods,
};
use menura_representations::names::ColumnName;

use crate::body::{SelectBody, text_items};
use crate::dialect::Dialect;
use crate::error::{GenerateError, InvariantViolation};
use crate::identifiers::quote;
use crate::steps::{StepWriter, WrittenNode, error};

/// The alias of the input rows.
const ROWS: &str = "\"menura_rows\"";

/// The alias of the periods t.
const KEYS: &str = "\"menura_keys\"";

impl<'input> StepWriter<'input> {
    /// The body of `node`, a `Window`; any other node is not one this function generates.
    pub(crate) fn repeat_window(
        &mut self,
        node: &'input PlanNode,
    ) -> Result<SelectBody, GenerateError> {
        let Operation::Window {
            input,
            dimension,
            periods,
            keys,
            key,
            period,
        } = node.operation()
        else {
            return Err(error(InvariantViolation::NodeOutsideSlice, node));
        };
        let written = self.write(input)?;
        let written_keys = self.write_once(keys)?;
        self.parameters.start_node(node.origin());
        let time_type = &column_of(node, input, dimension)?.logical_type;
        let key_type = &column_of(node, keys, key)?.logical_type;
        let value = format!("{ROWS}.{}", quote(dimension.as_str()));
        let row_day = self.day_sql(node, input, &value, time_type)?;
        let key_column = quote(key.as_str());
        let key_day = self.day_sql(node, keys, &key_column, key_type)?;
        let dialect = self.dialect();
        // The columns of the periods t and of the first day of each (E6-4.12, E6-7.1).
        let (key_name, start_name) = (
            dialect.synthesized_column("key"),
            dialect.synthesized_column("key_start"),
        );
        let row_start = dialect.period_start(periods.grain, &row_day);
        let key_start = dialect.period_start(periods.grain, &key_day);
        let window = window_condition(dialect, periods, &row_start, &start_name);
        let mut items = input_items(node, input, period)?;
        items.push(format!("{KEYS}.{key_name} AS {}", quote(period.as_str())));
        Ok(SelectBody {
            items: text_items(items),
            from: format!("{} AS {ROWS}", written.name),
            clauses: vec![
                format!(
                    "CROSS JOIN (SELECT DISTINCT {key_column} AS {key_name}, {key_start} AS {start_name} \
                     FROM {} WHERE {key_column} IS NOT NULL) AS {KEYS}",
                    written_keys.name
                ),
                format!("WHERE {value} IS NOT NULL AND {window}"),
            ],
        })
    }
}

/// The rows of the period t whose first day is the column `start_name` of the keys: the periods
/// from t back to the start for a cumulative window, back to the extent for a trailing one
/// (WIN-4.1).
fn window_condition(
    dialect: &dyn Dialect,
    periods: &WindowPeriods,
    row_start: &str,
    start_name: &str,
) -> String {
    let difference =
        dialect.period_index_difference(periods.grain, row_start, &format!("{KEYS}.{start_name}"));
    match periods.extent {
        WindowExtent::Cumulative => format!("{difference} >= 0"),
        WindowExtent::Trailing { periods } => {
            format!("{difference} BETWEEN 0 AND {}", periods.get() - 1)
        }
    }
}

impl<'input> StepWriter<'input> {
    /// The step of `node`, which several branches of a SQL-form query with a join read: the
    /// one of an equal node already written when `node` holds a `RelationJoin`, whose joined
    /// rows every branch shares (SQJ-5.1, E6-4.12); a new one otherwise, as [`Self::write`]
    /// does.
    pub(crate) fn write_shared(
        &mut self,
        node: &'input PlanNode,
    ) -> Result<WrittenNode, GenerateError> {
        if holds_relation_join(node) {
            self.write_once(node)
        } else {
            self.write(node)
        }
    }

    /// The step of `node`: the one of an equal node already written whose step carries the
    /// same columns (E6-4.14), else a new one written as [`Self::write`] does (E6-4.12: a node
    /// already emitted is not emitted again).
    pub(crate) fn write_once(
        &mut self,
        node: &'input PlanNode,
    ) -> Result<WrittenNode, GenerateError> {
        let found = self
            .written
            .iter()
            .find(|(written, _)| *written == node && self.carried.same(written, node))
            .map(|(_, step)| step.clone());
        match found {
            Some(step) => Ok(step),
            None => self.write(node),
        }
    }
}

/// The column `name` of `source`, read by `node`.
fn column_of<'plan>(
    node: &PlanNode,
    source: &'plan PlanNode,
    name: &ColumnName,
) -> Result<&'plan SchemaColumn, GenerateError> {
    source
        .schema()
        .columns()
        .iter()
        .find(|column| &column.name == name)
        .ok_or_else(|| error(InvariantViolation::UnknownColumn, node))
}

/// Each column of `input`, read from the input rows, in the order of the schema of `node`,
/// which ends with `period`.
fn input_items(
    node: &PlanNode,
    input: &PlanNode,
    period: &ColumnName,
) -> Result<Vec<String>, GenerateError> {
    let columns = node.schema().columns();
    let (last, passed) = columns
        .split_last()
        .ok_or_else(|| error(InvariantViolation::UnknownColumn, node))?;
    if &last.name != period || passed.len() != input.schema().columns().len() {
        return Err(error(InvariantViolation::UnknownColumn, node));
    }
    passed
        .iter()
        .zip(input.schema().columns())
        .map(|(column, read)| {
            if column.name == read.name {
                let name = quote(column.name.as_str());
                Ok(format!("{ROWS}.{name} AS {name}"))
            } else {
                Err(error(InvariantViolation::UnknownColumn, node))
            }
        })
        .collect()
}

/// Whether `node` or a node under it is a `RelationJoin`.
pub(crate) fn holds_relation_join(node: &PlanNode) -> bool {
    node.any_node(|found| matches!(found.operation(), Operation::RelationJoin { .. }))
}

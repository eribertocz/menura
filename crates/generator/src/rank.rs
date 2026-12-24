//! The step of a `Rank` node (RNK-7.1, RNK-7.3, RNK-7.4): the columns of its input, then one
//! window function per rank column over every input row, cast to the rank column type (E6-4.5,
//! E6-7.9). The dialect writes the partition and order terms (E6-4.8, E6-7.14, E6-7.15). It
//! reads the output columns after their cast, never the components (RNK-4). The SQL shape is
//! fixed by golden files only (E6-4.14).

use menura_contracts::types::query::{Direction, NullsOrder};
use menura_representations::logical_plan::{OutputSchema, PlanNode, RankColumn, SortItem};

use crate::body::{SelectBody, text_items};
use crate::dialect::Dialect;
use crate::error::{GenerateError, InvariantViolation};
use crate::identifiers::quote;
use crate::steps::{StepWriter, error};

impl<'input> StepWriter<'input> {
    /// The body of the `Rank` `node` over `input` with `rankings`.
    pub(crate) fn rank(
        &mut self,
        node: &'input PlanNode,
        input: &'input PlanNode,
        rankings: &[RankColumn],
    ) -> Result<SelectBody, GenerateError> {
        let written = self.write(input)?;
        self.parameters.start_node(node.origin());
        let mut items: Vec<String> = input
            .schema()
            .columns()
            .iter()
            .map(|column| quote(column.name.as_str()))
            .collect();
        for ranking in rankings {
            let column = node
                .schema()
                .columns()
                .iter()
                .find(|column| column.name == ranking.name)
                .ok_or_else(|| error(InvariantViolation::UnknownColumn, node))?;
            let dialect = self.dialect();
            let over = window(dialect, ranking, input.schema())
                .ok_or_else(|| error(InvariantViolation::UnknownColumn, node))?;
            let call = format!("{} OVER ({over})", dialect.rank_function(ranking.method));
            let value = dialect
                .rank_cast(&call, &column.logical_type)
                .ok_or_else(|| error(InvariantViolation::UnsupportedType, node))?;
            items.push(format!("{value} AS {}", quote(ranking.name.as_str())));
        }
        Ok(SelectBody {
            items: text_items(items),
            from: written.name,
            clauses: Vec::new(),
        })
    }
}

/// `PARTITION BY …` when the entry has partition columns, then `ORDER BY …` with an explicit
/// direction and NULL placement for each term (E6-4.8, E6-7.15), over the columns of `input`; `None`
/// when it names a column `input` does not have.
fn window(dialect: &dyn Dialect, ranking: &RankColumn, input: &OutputSchema) -> Option<String> {
    let order = ranking
        .order_by
        .iter()
        .map(|item| order_term(dialect, item, input))
        .collect::<Option<Vec<_>>>()?;
    let order = format!("ORDER BY {}", order.join(", "));
    if ranking.partition_by.is_empty() {
        return Some(order);
    }
    let partition = ranking
        .partition_by
        .iter()
        .map(|name| {
            let column = input.columns().iter().find(|column| column.name == *name)?;
            Some(dialect.partition_terms(&quote(name.as_str()), &column.logical_type))
        })
        .collect::<Option<Vec<_>>>()?;
    Some(format!("PARTITION BY {} {order}", partition.join(", ")))
}

/// The ordering terms of `item` over the columns of `input`.
fn order_term(dialect: &dyn Dialect, item: &SortItem, input: &OutputSchema) -> Option<String> {
    let column = input
        .columns()
        .iter()
        .find(|column| column.name == item.column)?;
    let direction = match item.direction {
        Direction::Asc => "ASC",
        Direction::Desc => "DESC",
    };
    let nulls = match item.nulls {
        NullsOrder::First => "NULLS FIRST",
        NullsOrder::Last => "NULLS LAST",
    };
    Some(dialect.window_sort_terms(
        &quote(item.column.as_str()),
        &column.logical_type,
        direction,
        nulls,
    ))
}

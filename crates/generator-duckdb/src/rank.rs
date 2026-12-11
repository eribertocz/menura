//! The step of a `Rank` node (RNK-7.1, RNK-7.3): the columns of its input, then one window
//! function per rank column over every input row, cast to `BIGINT` (E6-4.5). It reads the
//! output columns after their cast, never the components (RNK-4). The SQL shape is fixed by
//! golden files only (E6-4.14).

use menura_contracts::types::query::{Direction, NullsOrder, RankMethod};
use menura_representations::logical_plan::{PlanNode, RankColumn, SortItem};

use crate::body::SelectBody;
use crate::error::GenerateError;
use crate::identifiers::quote;
use crate::steps::{StepWriter, column_type};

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
            let rank_type = column_type(node, ranking.name.as_str())?;
            items.push(format!(
                "CAST({} OVER ({}) AS {rank_type}) AS {}",
                function(ranking.method),
                window(ranking),
                quote(ranking.name.as_str())
            ));
        }
        Ok(SelectBody {
            items,
            from: written.name,
            clauses: Vec::new(),
        })
    }
}

/// `RANK()` or `DENSE_RANK()` (RNK-2.4).
fn function(method: RankMethod) -> &'static str {
    match method {
        RankMethod::Rank => "RANK()",
        RankMethod::DenseRank => "DENSE_RANK()",
    }
}

/// `PARTITION BY …` when the entry has partition columns, then `ORDER BY …` with an explicit
/// direction and NULL placement for each term (E6-4.8).
fn window(ranking: &RankColumn) -> String {
    let order: Vec<String> = ranking.order_by.iter().map(order_term).collect();
    let order = format!("ORDER BY {}", order.join(", "));
    if ranking.partition_by.is_empty() {
        return order;
    }
    let partition: Vec<String> = ranking
        .partition_by
        .iter()
        .map(|column| quote(column.as_str()))
        .collect();
    format!("PARTITION BY {} {order}", partition.join(", "))
}

/// `"column" DESC NULLS LAST`.
fn order_term(item: &SortItem) -> String {
    let direction = match item.direction {
        Direction::Asc => "ASC",
        Direction::Desc => "DESC",
    };
    let nulls = match item.nulls {
        NullsOrder::First => "NULLS FIRST",
        NullsOrder::Last => "NULLS LAST",
    };
    format!("{} {direction} {nulls}", quote(item.column.as_str()))
}

#[cfg(test)]
mod tests {
    use menura_contracts::types::query::{Direction, NullsOrder, RankMethod};
    use menura_representations::logical_plan::{RankColumn, SortItem};
    use menura_representations::names::ColumnName;

    use super::{function, window};

    #[test]
    fn rnk_7_1_window_writes_partition_and_explicit_null_order() {
        let ranking = RankColumn {
            name: ColumnName::new("rank_in_region"),
            partition_by: vec![ColumnName::new("region")],
            order_by: vec![SortItem {
                column: ColumnName::new("revenue"),
                direction: Direction::Desc,
                nulls: NullsOrder::Last,
            }],
            method: RankMethod::DenseRank,
        };
        assert_eq!(function(ranking.method), "DENSE_RANK()");
        assert_eq!(
            window(&ranking),
            "PARTITION BY \"region\" ORDER BY \"revenue\" DESC NULLS LAST"
        );
        let whole = RankColumn {
            partition_by: Vec::new(),
            ..ranking
        };
        assert_eq!(window(&whole), "ORDER BY \"revenue\" DESC NULLS LAST");
    }
}

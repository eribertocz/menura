//! The values a `Window` node carries (WIN-6.2, WIN-4.2).

use std::num::NonZeroU64;

use menura_contracts::types::common::Grain;

/// The periods W(t) of a `Window` node, at the query grain (WIN-4.2, WIN-5).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WindowPeriods {
    /// The query grain g of the time dimension: the grain of the periods p and t.
    pub grain: Grain,
    /// Which periods of grain g the window W(t) holds.
    pub extent: WindowExtent,
}

/// Which periods p the window W(t) of a period t holds, compared by their index (WIN-4.1).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WindowExtent {
    /// `cumulative`: every p with index(p) ≤ index(t).
    Cumulative,
    /// `trailing`: every p with index(t) − N < index(p) ≤ index(t), N being `periods`, a model
    /// constant (WIN-4.9).
    Trailing {
        /// The number of periods N.
        periods: NonZeroU64,
    },
}

#[cfg(test)]
mod tests {
    use std::num::NonZeroU64;

    use menura_contracts::types::common::{Grain, LogicalType};

    use super::{WindowExtent, WindowPeriods};
    use crate::logical_plan::{Operation, OutputSchema, PlanNode, SchemaColumn};
    use crate::names::ColumnName;
    use crate::test_support::{in_model, name};

    fn date_column(text: &str, nullable: bool) -> SchemaColumn {
        SchemaColumn {
            name: ColumnName::new(text),
            logical_type: LogicalType::Date,
            nullable,
        }
    }

    fn scan(dataset: &str, column: &str) -> PlanNode {
        PlanNode::new(
            Operation::Scan {
                dataset: name(dataset),
                row_identity: None,
            },
            OutputSchema::new(vec![date_column(column, true)]),
            in_model("/semantic_model/0/datasets/0"),
        )
        .expect("a valid plan node")
    }

    #[test]
    fn win_6_2_a_window_reads_its_input_then_the_result_it_reads_its_keys_from() {
        let window = PlanNode::new(
            Operation::Window {
                input: Box::new(scan("ORDERS", "ORDER_DATE")),
                dimension: ColumnName::new("ORDER_DATE"),
                periods: WindowPeriods {
                    grain: Grain::Month,
                    extent: WindowExtent::Trailing {
                        periods: NonZeroU64::MIN,
                    },
                },
                keys: Box::new(scan("RESULT", "dimension_1")),
                key: ColumnName::new("dimension_1"),
                period: ColumnName::new("menura.period"),
            },
            OutputSchema::new(vec![
                date_column("ORDER_DATE", true),
                date_column("menura.period", false),
            ]),
            in_model("/semantic_model/0/metrics/0"),
        )
        .expect("a valid plan node");
        let inputs: Vec<&PlanNode> = window.inputs();
        assert_eq!(inputs.len(), 2);
        assert!(matches!(
            inputs.first().map(|input| input.operation()),
            Some(Operation::Scan { dataset, .. }) if dataset == &name("ORDERS")
        ));
        assert!(matches!(
            inputs.get(1).map(|input| input.operation()),
            Some(Operation::Scan { dataset, .. }) if dataset == &name("RESULT")
        ));
        assert!(window.is_simple_plan());
    }
}

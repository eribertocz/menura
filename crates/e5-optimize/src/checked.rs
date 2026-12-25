//! The plan nodes E5 builds, each checked against the schema its operation defines (E4-3).
//! E5 never fails (E5-3.8): a node whose schema breaks its operation's is a defect of the stage
//! that built its inputs, and the rewrite that would build it is not applied.

use menura_representations::logical_plan::{Operation, OutputSchema, PlanNode};
use menura_representations::origin::Origin;

/// The node of `operation`, `schema` and `origin`; `None` when `schema` breaks the schema
/// `operation` defines, so that the rewrite building it is not applied.
pub(crate) fn node(operation: Operation, schema: OutputSchema, origin: Origin) -> Option<PlanNode> {
    PlanNode::new(operation, schema, origin).ok()
}

/// `node` over the inputs of `operation`, its schema derived again from them; `node` itself,
/// unchanged, when that schema breaks the operation's, so that the rewrite is not applied.
pub(crate) fn rebuilt_node(node: &PlanNode, operation: Operation) -> PlanNode {
    node.with_operation(operation)
        .unwrap_or_else(|_| node.clone())
}

/// The node of `operation`, `schema` and `origin`, the rewrite of `original`; `original`
/// itself, unchanged, when `schema` breaks the schema `operation` defines, so that the rewrite
/// is not applied.
pub(crate) fn node_or(
    original: &PlanNode,
    operation: Operation,
    schema: OutputSchema,
    origin: Origin,
) -> PlanNode {
    PlanNode::new(operation, schema, origin).unwrap_or_else(|_| original.clone())
}

#[cfg(test)]
mod tests {
    use menura_contracts::types::common::LogicalType;
    use menura_model::expression::{Expression, Literal};
    use menura_model::internal_model::NormalizedName;
    use menura_representations::logical_plan::{Operation, OutputSchema, PlanNode, SchemaColumn};
    use menura_representations::names::ColumnName;
    use menura_representations::origin::{Origin, QueryLocation};

    use super::{node, node_or, rebuilt_node};

    fn origin() -> Origin {
        Origin::Query(QueryLocation::new("/query", None))
    }

    fn schema(names: &[&str]) -> OutputSchema {
        OutputSchema::new(
            names
                .iter()
                .map(|name| SchemaColumn {
                    name: ColumnName::new(name),
                    logical_type: LogicalType::Text,
                    nullable: true,
                })
                .collect(),
        )
    }

    fn scan(names: &[&str]) -> PlanNode {
        let operation = Operation::Scan {
            dataset: NormalizedName::new("ORDERS"),
            row_identity: None,
        };
        node(operation, schema(names), origin()).expect("a valid scan")
    }

    fn filter(input: PlanNode) -> Operation {
        Operation::Filter {
            input: Box::new(input),
            predicate: Expression::Literal(Literal::Boolean(true)),
        }
    }

    #[test]
    fn e5_3_8_a_node_whose_schema_breaks_its_operation_is_not_built() {
        assert!(node(filter(scan(&["REGION"])), schema(&["OTHER"]), origin()).is_none());
        assert!(node(filter(scan(&["REGION"])), schema(&["REGION"]), origin()).is_some());
    }

    #[test]
    fn e5_3_8_a_rewrite_whose_node_is_malformed_keeps_the_original() {
        let original = scan(&["REGION"]);
        let kept = node_or(&original, filter(scan(&["REGION"])), schema(&[]), origin());
        assert_eq!(kept, original);
        let built = node_or(
            &original,
            filter(scan(&["REGION"])),
            schema(&["REGION"]),
            origin(),
        );
        assert!(matches!(built.operation(), Operation::Filter { .. }));
    }

    #[test]
    fn e5_3_8_a_rebuilt_node_takes_its_new_input_columns_or_stays_unchanged() {
        let original =
            node(filter(scan(&["REGION"])), schema(&["REGION"]), origin()).expect("a valid filter");
        let rebuilt = rebuilt_node(&original, filter(scan(&["AMOUNT"])));
        assert_eq!(rebuilt.schema(), &schema(&["AMOUNT"]));
        let stitch = Operation::Stitch {
            branches: Vec::new(),
            keys: Vec::new(),
            columns: Vec::new(),
        };
        let empty = node(stitch, schema(&[]), origin()).expect("a valid stitch");
        let malformed = Operation::Concatenate {
            inputs: vec![scan(&["REGION"])],
        };
        assert_eq!(rebuilt_node(&empty, malformed), empty);
    }
}

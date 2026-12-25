//! A plan rebuilt with its inputs mapped, for the plans of nested queries (SQN-4).

use menura_representations::logical_plan::{Operation, PlanNode};

use crate::error::PlanError;

/// `node` with each input replaced by what `map` returns for it. Only the nodes of a block
/// that can read a nested query are entered: joins, filters, deduplication, aggregation,
/// projection, stitching, lookups, the concatenation of grouping sets, ranking, window
/// functions, `DISTINCT`, sorting and limiting. Any other node, such as a
/// row-policy node, which reads a dataset of the model only (E4-6.11), is returned unchanged.
///
/// # Errors
///
/// What `map` returns.
pub(super) fn map_inputs(
    node: &PlanNode,
    map: &mut impl FnMut(&PlanNode) -> Result<PlanNode, PlanError>,
) -> Result<PlanNode, PlanError> {
    let operation = match node.operation().clone() {
        operation @ (Operation::Join { .. } | Operation::RelationJoin { .. }) => {
            joined(operation, map)?
        }
        operation @ (Operation::Stitch { .. }
        | Operation::Lookup { .. }
        | Operation::Concatenate { .. }) => combined(operation, map)?,
        operation => match single_input(operation, map)? {
            Some(operation) => operation,
            None => return Ok(node.clone()),
        },
    };
    Ok(PlanNode::new(
        operation,
        node.schema().clone(),
        node.origin().clone(),
    ))
}

/// `operation`, a join, with both inputs mapped.
fn joined(
    operation: Operation,
    map: &mut impl FnMut(&PlanNode) -> Result<PlanNode, PlanError>,
) -> Result<Operation, PlanError> {
    let mut mapped = |input: &PlanNode| map(input).map(Box::new);
    Ok(match operation {
        Operation::Join {
            left,
            right,
            relationship,
            kind,
            on,
            temporal,
            right_prefix,
        } => Operation::Join {
            left: mapped(&left)?,
            right: mapped(&right)?,
            relationship,
            kind,
            on,
            temporal,
            right_prefix,
        },
        Operation::RelationJoin {
            left,
            right,
            relation,
            kind,
            condition,
            relationships,
            right_prefix,
        } => Operation::RelationJoin {
            left: mapped(&left)?,
            right: mapped(&right)?,
            relation,
            kind,
            condition,
            relationships,
            right_prefix,
        },
        other => other,
    })
}

/// `operation`, a `Stitch`, a `Lookup` or the `Concatenate` of the grouping sets of a block
/// (SQG-5.1), with every input mapped.
fn combined(
    operation: Operation,
    map: &mut impl FnMut(&PlanNode) -> Result<PlanNode, PlanError>,
) -> Result<Operation, PlanError> {
    Ok(match operation {
        Operation::Stitch {
            branches,
            keys,
            columns,
        } => Operation::Stitch {
            branches: branches.iter().map(&mut *map).collect::<Result<_, _>>()?,
            keys,
            columns,
        },
        Operation::Lookup {
            result,
            value,
            mapping,
            columns,
        } => Operation::Lookup {
            result: Box::new(map(&result)?),
            value: Box::new(map(&value)?),
            mapping,
            columns,
        },
        Operation::Concatenate { inputs } => Operation::Concatenate {
            inputs: inputs.iter().map(&mut *map).collect::<Result<_, _>>()?,
        },
        other => other,
    })
}

/// `operation` with its one input mapped, when it is a node of a block with one input;
/// `None` for any other node.
fn single_input(
    operation: Operation,
    map: &mut impl FnMut(&PlanNode) -> Result<PlanNode, PlanError>,
) -> Result<Option<Operation>, PlanError> {
    let mut mapped = |input: &PlanNode| map(input).map(Box::new);
    Ok(Some(match operation {
        Operation::Filter { input, predicate } => Operation::Filter {
            input: mapped(&input)?,
            predicate,
        },
        Operation::Deduplicate {
            input,
            group,
            identity,
        } => Operation::Deduplicate {
            input: mapped(&input)?,
            group,
            identity,
        },
        Operation::Aggregate {
            input,
            keys,
            components,
        } => Operation::Aggregate {
            input: mapped(&input)?,
            keys,
            components,
        },
        Operation::Project { input, expressions } => Operation::Project {
            input: mapped(&input)?,
            expressions,
        },
        Operation::Rank { input, rankings } => Operation::Rank {
            input: mapped(&input)?,
            rankings,
        },
        Operation::Sort { input, items } => Operation::Sort {
            input: mapped(&input)?,
            items,
        },
        Operation::Limit { input, rows } => Operation::Limit {
            input: mapped(&input)?,
            rows,
        },
        Operation::Distinct { input } => Operation::Distinct {
            input: mapped(&input)?,
        },
        Operation::WindowFunctions { input, functions } => Operation::WindowFunctions {
            input: mapped(&input)?,
            functions,
        },
        _ => return Ok(None),
    }))
}

#[cfg(test)]
mod tests {
    use menura_contracts::types::common::LogicalType;
    use menura_model::expression::{Expression, Literal};
    use menura_model::internal_model::NormalizedName;
    use menura_representations::logical_plan::{
        JoinKind, LookupColumn, LookupKey, Operation, OutputSchema, PlanNode, SchemaColumn,
        StitchColumn,
    };
    use menura_representations::names::{ColumnName, ColumnPrefix};
    use menura_representations::origin::{Origin, QueryLocation};

    use super::map_inputs;
    use crate::error::PlanError;

    fn node(operation: Operation) -> PlanNode {
        PlanNode::new(
            operation,
            OutputSchema::new(vec![SchemaColumn {
                name: ColumnName::new("region"),
                logical_type: LogicalType::Text,
                nullable: true,
            }]),
            Origin::Query(QueryLocation::new("/query", None)),
        )
    }

    fn scan(dataset: &str) -> PlanNode {
        node(Operation::Scan {
            dataset: NormalizedName::new(dataset),
            row_identity: None,
        })
    }

    /// `plan` with every scan of `VIRTUAL` replaced by a scan of `SPLICED`.
    fn renamed(plan: &PlanNode) -> Result<PlanNode, PlanError> {
        match plan.operation() {
            Operation::Scan { dataset, .. } if dataset.as_str() == "VIRTUAL" => Ok(scan("SPLICED")),
            _ => map_inputs(plan, &mut renamed),
        }
    }

    fn scanned(plan: &PlanNode, datasets: &mut Vec<String>) {
        if let Operation::Scan { dataset, .. } = plan.operation() {
            datasets.push(dataset.as_str().to_owned());
        }
        for input in plan.inputs() {
            scanned(input, datasets);
        }
    }

    #[test]
    fn sqn_7_1_relationship_joins_stitches_and_lookups_are_entered() {
        let join = node(Operation::Join {
            left: Box::new(scan("VIRTUAL")),
            right: Box::new(scan("DEPT")),
            relationship: NormalizedName::new("EMP_DEPT"),
            kind: JoinKind::Left,
            on: Vec::new(),
            temporal: None,
            right_prefix: ColumnPrefix::new("EMP_DEPT."),
        });
        let stitch = node(Operation::Stitch {
            branches: vec![join, scan("VIRTUAL")],
            keys: vec![ColumnName::new("region")],
            columns: vec![StitchColumn {
                name: ColumnName::new("amount"),
                branch: 0,
                empty_value: None,
            }],
        });
        let filter = node(Operation::Filter {
            input: Box::new(scan("VIRTUAL")),
            predicate: Expression::Literal(Literal::Boolean(true)),
        });
        let lookup = node(Operation::Lookup {
            result: Box::new(stitch),
            value: Box::new(filter),
            mapping: vec![LookupKey::Equal {
                result: ColumnName::new("region"),
                value: ColumnName::new("region"),
            }],
            columns: vec![LookupColumn {
                value: ColumnName::new("amount"),
                name: ColumnName::new("context_1_component_1"),
                empty_value: None,
            }],
        });

        let mapped = renamed(&lookup).unwrap();

        let mut datasets = Vec::new();
        scanned(&mapped, &mut datasets);
        assert_eq!(datasets, ["SPLICED", "DEPT", "SPLICED", "SPLICED"]);
        assert_eq!(mapped.schema(), lookup.schema());
    }

    #[test]
    fn sqn_7_1_every_single_input_node_of_a_block_is_entered() {
        let deduplicate = node(Operation::Deduplicate {
            input: Box::new(scan("VIRTUAL")),
            group: Vec::new(),
            identity: Vec::new(),
        });
        let aggregate = node(Operation::Aggregate {
            input: Box::new(deduplicate),
            keys: Vec::new(),
            components: Vec::new(),
        });
        let project = node(Operation::Project {
            input: Box::new(aggregate),
            expressions: Vec::new(),
        });
        let rank = node(Operation::Rank {
            input: Box::new(project),
            rankings: Vec::new(),
        });
        let sort = node(Operation::Sort {
            input: Box::new(rank),
            items: Vec::new(),
        });
        let limit = node(Operation::Limit {
            input: Box::new(sort),
            rows: 5,
        });

        let mapped = renamed(&limit).unwrap();

        let mut datasets = Vec::new();
        scanned(&mapped, &mut datasets);
        assert_eq!(datasets, ["SPLICED"]);
        assert!(matches!(
            mapped.operation(),
            Operation::Limit { rows: 5, .. }
        ));
    }
}
